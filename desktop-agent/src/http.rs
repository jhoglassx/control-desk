//! HTTP requests sent by deck keys, for home automation and webhooks.
//!
//! The address, headers and body may hold secrets. They reach curl through its stdin, never the
//! command line, and no message repeats them.
use crate::{process, Result};
use serde::Deserialize;
use std::time::Duration;

const MAX_URL: usize = 2_000;
const MAX_HEADERS: usize = 20;
const MAX_HEADER: usize = 4_096;
const MAX_BODY: usize = 16 * 1024;
const METHODS: [&str; 5] = ["GET", "POST", "PUT", "PATCH", "DELETE"];
/// These describe how the message travels, so only curl can fill them in correctly.
const AUTOMATIC: [&str; 3] = ["content-length", "transfer-encoding", "expect"];

#[derive(Deserialize, Default)]
#[serde(default)]
struct Extra {
    method: String,
    headers: Vec<String>,
    body: String,
}

fn valid_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    let Some(rest) = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://")) else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority.rsplit('@').next().unwrap_or_default();
    !host.is_empty()
        && !host.starts_with(':')
        && url.chars().count() <= MAX_URL
        && !url.chars().any(|c| c.is_control() || c.is_whitespace())
}

/// Paths and queries travel in ASCII; the host is left for curl to resolve.
fn ascii_path(url: &str) -> String {
    let host = url.find("://").map_or(0, |i| i + 3);
    let path = url[host..].find(['/', '?', '#']).map_or(url.len(), |i| host + i);
    let encoded = url[path..].bytes().map(|b| if b.is_ascii() { char::from(b).into() } else { format!("%{b:02X}") });
    url[..path].to_string() + &encoded.collect::<String>()
}

fn parse_header(line: &str) -> Result<(&str, &str)> {
    let (name, value) = line.split_once(':').ok_or("Escreva cada cabeçalho como Nome: valor")?;
    let value = value.trim();
    let token = |c: char| c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c);
    if name.is_empty() || !name.chars().all(token) || value.chars().any(char::is_control) || line.len() > MAX_HEADER {
        return Err("Há um cabeçalho inválido no pedido. Edite a tecla.".into());
    }
    Ok((name, value))
}

fn option(config: &mut String, name: &str, value: &str) {
    config.push_str(name);
    config.push_str(" = \"");
    for c in value.chars() {
        match c {
            '\\' => config.push_str("\\\\"),
            '"' => config.push_str("\\\""),
            '\n' => config.push_str("\\n"),
            '\r' => config.push_str("\\r"),
            '\t' => config.push_str("\\t"),
            c => config.push(c),
        }
    }
    config.push_str("\"\n");
}

/// Checks a request and writes it as curl options.
pub fn config(url: &str, extra: &str) -> Result<String> {
    if !valid_url(url) {
        return Err("Informe um endereço http ou https válido".into());
    }
    let extra: Extra = match extra.trim() {
        "" => Extra::default(),
        text => serde_json::from_str(text).map_err(|_| "Pedido inválido. Edite a tecla.")?,
    };
    let method = if extra.method.is_empty() { "GET" } else { &extra.method };
    if !METHODS.contains(&method) {
        return Err("Método inválido. Use GET, POST, PUT, PATCH ou DELETE.".into());
    }
    if extra.headers.len() > MAX_HEADERS {
        return Err(format!("Um pedido pode ter até {MAX_HEADERS} cabeçalhos"));
    }
    if extra.body.len() > MAX_BODY {
        return Err(format!("O conteúdo do pedido pode ter até {} KB", MAX_BODY / 1024));
    }
    // Windows would take Ctrl+Z as the end of the options.
    if extra.body.chars().any(|c| c.is_control() && !"\t\r\n".contains(c)) {
        return Err("O conteúdo do pedido tem caracteres inválidos".into());
    }
    let mut config = String::new();
    option(&mut config, "url", &ascii_path(url));
    option(&mut config, "request", method);
    // Without a value this keeps curl from sending "Expect: 100-continue".
    option(&mut config, "header", "Expect:");
    let mut typed = false;
    for line in &extra.headers {
        let (name, value) = parse_header(line)?;
        if AUTOMATIC.contains(&name.to_ascii_lowercase().as_str()) {
            continue;
        }
        typed |= name.eq_ignore_ascii_case("content-type");
        // curl drops "Name:" and sends an empty header for "Name;".
        let line = if value.is_empty() { format!("{name};") } else { format!("{name}: {value}") };
        option(&mut config, "header", &line);
    }
    if !extra.body.is_empty() {
        if !typed {
            let json = serde_json::from_str::<serde::de::IgnoredAny>(&extra.body).is_ok();
            let kind = if json { "application/json" } else { "text/plain; charset=utf-8" };
            option(&mut config, "header", &format!("Content-Type: {kind}"));
        }
        // Unlike "data", a leading @ is not a file name here.
        option(&mut config, "data-raw", &extra.body);
    } else if matches!(method, "POST" | "PUT" | "PATCH") {
        option(&mut config, "header", "Content-Length: 0"); // some servers insist on it
    }
    Ok(config)
}

pub fn send(url: &str, extra: &str) -> Result<()> {
    send_within(url, extra, 10)
}

/// Redirects are not followed: curl would hand headers such as `X-Api-Key` to the next host.
fn send_within(url: &str, extra: &str, seconds: u64) -> Result<()> {
    let config = config(url, extra)?;
    let max_time = seconds.to_string();
    let args = [
        "--disable", // ignores ~/.curlrc; only works as the first option
        "--silent",
        "--globoff",
        "--proto",
        "=http,https",
        "--max-time",
        &max_time,
        "--max-filesize",
        "1048576",
        "--user-agent",
        "control-desk-agent",
        "--output",
        if cfg!(windows) { "NUL" } else { "/dev/null" },
        "--write-out",
        "%{http_code}",
        "--config",
        "-",
    ];
    let output = process::output(&process::curl(), &args, Some(config), Duration::from_secs(seconds + 2))
        .map_err(|_| "Não foi possível enviar o pedido neste computador.")?;
    let status = String::from_utf8_lossy(&output.stdout).trim().parse().unwrap_or(0);
    outcome(status, output.status.code())
}

/// The status decides even if curl gave up on a long answer afterwards.
fn outcome(status: u16, exit: Option<i32>) -> Result<()> {
    Err(match (status, exit) {
        (200..=299, _) => return Ok(()),
        (300..=399, _) => {
            format!("O endereço respondeu com um redirecionamento ({status}). Use o endereço final na tecla.")
        }
        (400.., _) => format!("O endereço respondeu com o erro {status}."),
        (_, Some(3)) => "Informe um endereço http ou https válido".into(),
        (_, Some(6)) => "Endereço não encontrado. Confira o endereço e a rede do computador.".into(),
        (_, Some(7)) => "Não foi possível conectar ao endereço. Confira se o aparelho ou serviço está ligado.".into(),
        (_, Some(28)) => "O endereço demorou demais para responder.".into(),
        (_, Some(51 | 60)) => "O certificado de segurança do endereço é inválido.".into(),
        (_, Some(35)) => "Não foi possível abrir uma conexão segura com o endereço.".into(),
        _ => "O endereço não respondeu corretamente.".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread::JoinHandle;

    /// Answers one request and returns it as received.
    fn server(answer: &'static str) -> (String, JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let received = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let (mut raw, mut buffer) = (Vec::new(), [0; 4096]);
            loop {
                let n = stream.read(&mut buffer).unwrap();
                raw.extend_from_slice(&buffer[..n]);
                let text = String::from_utf8_lossy(&raw);
                if let Some((head, body)) = text.split_once("\r\n\r\n") {
                    let length = head.lines().find_map(|l| l.strip_prefix("Content-Length: "));
                    if n == 0 || body.len() >= length.map_or(0, |l| l.parse().unwrap()) {
                        break;
                    }
                }
            }
            stream.write_all(answer.as_bytes()).unwrap();
            if answer.is_empty() || answer.contains("endless") {
                let _ = stream.read(&mut buffer); // holds the connection until curl gives up
            }
            String::from_utf8(raw).unwrap()
        });
        (url, received)
    }

    const OK: &str = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok";

    fn exchange(path: &str, extra: &str) -> (String, String) {
        let (url, received) = server(OK);
        send(&(url + path), extra).unwrap();
        let text = received.join().unwrap();
        let (head, body) = text.split_once("\r\n\r\n").unwrap();
        (head.into(), body.into())
    }

    #[test]
    fn a_blank_extra_is_a_plain_get() {
        let (head, body) = exchange("/luz/[1-3]/{a,b}?nome=João", " ");
        assert!(head.starts_with("GET /luz/[1-3]/{a,b}?nome=Jo%C3%A3o HTTP/1.1\r\n"), "{head}");
        assert!(!head.contains("Content-") && body.is_empty(), "{head}");
    }

    #[test]
    fn methods_headers_and_bodies_arrive_unchanged() {
        for method in METHODS {
            for body in
                ["", "@/etc/hosts", "\"a\\n\\\" \\\\ 'b'\r\n\tção 🎬\nurl = \"x\"\n# {{y}} %41", &"\"".repeat(MAX_BODY)]
            {
                let headers = ["X-Key: a\"b\\c # ç", "x-empty:", "Content-Length: 999", "Expect: 100-continue"];
                let extra = json!({"method": method, "headers": headers, "body": body}).to_string();
                let (head, received) = exchange("/", &extra);
                assert!(head.starts_with(&format!("{method} / HTTP/1.1\r\n")), "{head}");
                assert!(head.contains("\r\nX-Key: a\"b\\c # ç\r\n") && head.contains("\r\nx-empty:"), "{head}");
                assert!(!head.contains("999") && !head.contains("Expect"), "{head}");
                assert!(!head.contains("urlencoded"), "{head}");
                assert_eq!(received, body);
                let length = format!("Content-Length: {}", body.len());
                assert_eq!(head.contains(&length), !body.is_empty() || !matches!(method, "GET" | "DELETE"), "{head}");
            }
        }
    }

    #[test]
    fn the_content_type_follows_the_body_unless_given() {
        let sent = |headers: &[&str], body: &str| {
            let head = exchange("/", &json!({"method": "POST", "headers": headers, "body": body}).to_string()).0;
            let kinds: Vec<_> = head.lines().filter(|l| l.to_lowercase().starts_with("content-type")).collect();
            kinds.join("|")
        };
        assert_eq!(sent(&[], r#"{"on": true}"#), "Content-Type: application/json");
        assert_eq!(sent(&[], "{on}"), "Content-Type: text/plain; charset=utf-8");
        assert_eq!(sent(&["content-type: text/xml"], "{}"), "content-type: text/xml");
    }

    #[test]
    fn only_2xx_is_success_and_redirects_stay_on_the_first_address() {
        let result = |answer| {
            let (url, received) = server(answer);
            let result = send_within(&(url + "/segredo"), r#"{"headers":["Authorization: segredo"]}"#, 1);
            received.join().unwrap();
            result
        };
        assert_eq!(result("HTTP/1.1 204 No Content\r\n\r\n"), Ok(()));
        let error = |answer| result(answer).unwrap_err();
        assert_eq!(
            error("HTTP/1.1 404 Not Found\r\nContent-Length: 7\r\n\r\nsegredo"),
            "O endereço respondeu com o erro 404."
        );
        assert!(error("HTTP/1.1 500 X\r\nContent-Length: 0\r\n\r\n").ends_with("erro 500."));
        assert!(error("").contains("demorou"));
        assert!(error("lixo\r\n\r\n").contains("corretamente"));
        // The answer is discarded: too long or never ending, the request was still accepted.
        assert_eq!(result("HTTP/1.1 200 OK\r\nContent-Length: 9000000\r\n\r\nendless"), Ok(()));
        assert_eq!(result("HTTP/1.1 200 OK\r\n\r\nendless"), Ok(()));

        let next = TcpListener::bind("127.0.0.1:0").unwrap();
        next.set_nonblocking(true).unwrap();
        let answer = format!(
            "HTTP/1.1 302 Found\r\nLocation: http://{}/\r\nContent-Length: 0\r\n\r\n",
            next.local_addr().unwrap()
        );
        assert!(error(answer.leak()).contains("redirecionamento (302)"));
        assert!(next.accept().is_err(), "nothing reaches the other address");
    }

    #[test]
    fn connection_problems_are_explained() {
        // A port just released may already belong to another test.
        assert!(send("http://127.0.0.1:1/segredo", "").unwrap_err().contains("conectar"));
        let (url, received) = server("not tls\r\n\r\n");
        drop(received); // a TLS greeting never completes a request there
        assert!(send_within(&url.replace("http:", "https:"), "", 1).is_err());
        for (exit, text) in [(6, "não encontrado"), (28, "demorou"), (60, "certificado"), (35, "segura")] {
            assert!(outcome(0, Some(exit)).unwrap_err().contains(text));
        }
    }

    #[test]
    fn mistakes_are_found_beforehand_and_never_repeated_in_the_message() {
        let long = format!("http://a/{}", "x".repeat(MAX_URL));
        let urls = [
            "",
            "a.com",
            "ftp://a",
            "file:///etc/hosts",
            "http://",
            "http:///segredo",
            "http://u:segredo@",
            "http://:80",
        ];
        for url in urls.into_iter().chain(["http://a/segredo b", "http://a/\nsegredo", &long]) {
            assert!(!config(url, "").unwrap_err().contains("segredo"), "{url}");
        }
        for extra in [
            json!({"method": "segredo"}),
            json!({"method": "get"}),
            json!({"headers": "segredo"}),
            json!({"headers": ["segredo"]}),
            json!({"headers": [": segredo"]}),
            json!({"headers": ["@segredo: x"]}),
            json!({"headers": ["Segredo : x"]}),
            json!({"headers": ["X: segredo\r\nY: z"]}),
            json!({"headers": [format!("X: {}", "x".repeat(MAX_HEADER))]}),
            json!({"headers": vec!["X: segredo"; MAX_HEADERS + 1]}),
            json!({"body": "segredo\u{1a}"}),
            json!({"body": "x".repeat(MAX_BODY + 1)}),
        ] {
            assert!(!config("http://a", &extra.to_string()).unwrap_err().contains("segredo"), "{extra}");
        }
        assert!(config("http://a", "{segredo").is_err_and(|e| !e.contains("segredo")));
        assert!(config("HTTPS://user:p@[::1]:8123?x#y", "{}").is_ok());
    }
}
