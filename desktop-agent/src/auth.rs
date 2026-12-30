use crate::files::write_private;
use crate::Result;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const PIN_TTL: Duration = Duration::from_secs(600);
const WINDOW: Duration = Duration::from_secs(300);
const MAX_PER_ADDRESS: u32 = 5;
/// Also bounds guessing from many addresses against the same six-digit PIN.
const MAX_TOTAL: u32 = 30;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Paired {
    pub id: String,
    pub name: String,
    pub created_at: u64,
    hash: String,
}

#[derive(Debug, PartialEq)]
pub enum PairError {
    Invalid,
    TooMany,
}

struct State {
    paired: Vec<Paired>,
    pin: Option<(String, Instant)>,
    failures: HashMap<IpAddr, (u32, Instant)>,
    total: (u32, Instant),
}

pub struct Auth {
    file: PathBuf,
    state: Mutex<State>,
}

fn random_hex(bytes: usize) -> String {
    let mut buffer = vec![0u8; bytes];
    getrandom::fill(&mut buffer).expect("system randomness");
    hex(&buffer)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hash(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

/// HMAC-SHA256 (RFC 2104).
fn hmac(key: &[u8], message: &[u8]) -> String {
    let mut block = [0u8; 64];
    if key.len() > block.len() {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let digest =
        |pad: u8, data: &[u8]| Sha256::new().chain_update(block.map(|b| b ^ pad)).chain_update(data).finalize();
    hex(&digest(0x5c, &digest(0x36, message)))
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Auth {
    /// Loads paired phones. The first run imports tokens of the previous agent, storing only hashes
    /// and leaving the old file untouched so that agent can still be used.
    pub fn open(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let file = dir.join("paired.json");
        let (paired, import) = match std::fs::read(&file) {
            Ok(raw) => (
                serde_json::from_slice(&raw)
                    .map_err(|e| format!("{} está inválido ({e}); o arquivo foi preservado", file.display()))?,
                false,
            ),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let legacy = std::fs::read_to_string(dir.join("agent_tokens.txt")).unwrap_or_default();
                let tokens = legacy.lines().map(str::trim).filter(|t| !t.is_empty());
                let list: Vec<Paired> = tokens
                    .enumerate()
                    .map(|(i, t)| Paired {
                        id: random_hex(6),
                        name: format!("Aparelho anterior {}", i + 1),
                        created_at: now(),
                        hash: hash(t),
                    })
                    .collect();
                (list, true)
            }
            Err(e) => return Err(e.to_string()),
        };
        let idle = Instant::now();
        let auth =
            Auth { file, state: Mutex::new(State { paired, pin: None, failures: HashMap::new(), total: (0, idle) }) };
        if import {
            auth.save(&auth.state.lock().unwrap().paired)?;
        }
        auth.new_pin();
        Ok(auth)
    }

    fn save(&self, paired: &[Paired]) -> Result<()> {
        serde_json::to_vec_pretty(paired)
            .map_err(|e| e.to_string())
            .and_then(|raw| write_private(&self.file, &raw))
            .map_err(|e| format!("Não foi possível salvar os aparelhos: {e}"))
    }

    pub fn new_pin(&self) -> String {
        // Rejection sampling keeps every PIN equally likely.
        let value = loop {
            let mut raw = [0u8; 4];
            getrandom::fill(&mut raw).expect("system randomness");
            let value = u32::from_le_bytes(raw) & 0xF_FFFF;
            if (100_000..1_000_000).contains(&value) {
                break value;
            }
        };
        let pin = value.to_string();
        let mut state = self.state.lock().unwrap();
        state.pin = Some((pin.clone(), Instant::now()));
        state.failures.clear();
        state.total = (0, Instant::now());
        pin
    }

    pub fn pin(&self) -> Option<String> {
        let state = self.state.lock().unwrap();
        state.pin.as_ref().filter(|(_, at)| at.elapsed() < PIN_TTL).map(|(pin, _)| pin.clone())
    }

    /// A PIN pairs exactly one phone.
    pub fn pair(&self, pin: &str, name: Option<&str>, address: IpAddr) -> std::result::Result<String, PairError> {
        let current = self.pin();
        let mut state = self.state.lock().unwrap();
        state.failures.retain(|_, (_, first)| first.elapsed() < WINDOW);
        if state.total.1.elapsed() >= WINDOW {
            state.total = (0, Instant::now());
        }
        let used = state.failures.get(&address).map_or(0, |f| f.0);
        if used >= MAX_PER_ADDRESS || state.total.0 >= MAX_TOTAL {
            return Err(PairError::TooMany);
        }
        if current.is_none_or(|expected| hash(&expected) != hash(pin.trim())) {
            state.failures.entry(address).or_insert((0, Instant::now())).0 += 1;
            state.total.0 += 1;
            return Err(PairError::Invalid);
        }
        let token = random_hex(32);
        let name = name.map(str::trim).filter(|n| !n.is_empty()).unwrap_or("Celular");
        let mut next = state.paired.clone();
        next.push(Paired {
            id: random_hex(6),
            name: name.chars().take(60).collect(),
            created_at: now(),
            hash: hash(&token),
        });
        self.save(&next).map_err(|_| PairError::Invalid)?;
        state.paired = next;
        state.pin = None;
        Ok(token)
    }

    pub fn is_valid(&self, token: &str) -> bool {
        let wanted = hash(token.trim());
        self.state.lock().unwrap().paired.iter().any(|p| p.hash == wanted)
    }

    /// One answer per paired phone. Only a phone that holds the token can recognise its own.
    pub fn proofs(&self, nonce: &str) -> Vec<String> {
        self.paired().iter().map(|p| hmac(p.hash.as_bytes(), nonce.as_bytes())).collect()
    }

    pub fn paired(&self) -> Vec<Paired> {
        self.state.lock().unwrap().paired.clone()
    }

    /// Revokes one phone, or every phone when `id` is absent.
    pub fn revoke(&self, id: Option<&str>) -> Result<usize> {
        let mut state = self.state.lock().unwrap();
        let next: Vec<Paired> = state.paired.iter().filter(|p| id.is_some_and(|id| p.id != id)).cloned().collect();
        let removed = state.paired.len() - next.len();
        self.save(&next)?;
        state.paired = next;
        Ok(removed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cd-auth-{}", random_hex(6)));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
    const PHONE: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(192, 168, 0, 9));

    #[test]
    fn pin_is_single_use_and_tokens_are_stored_hashed() {
        let dir = temp();
        let auth = Auth::open(&dir).unwrap();
        let pin = auth.pin().unwrap();
        let token = auth.pair(&pin, Some("Pixel"), PHONE).unwrap();
        assert!(auth.is_valid(&token));
        assert_eq!(auth.pair(&pin, None, PHONE), Err(PairError::Invalid));
        assert!(!std::fs::read_to_string(dir.join("paired.json")).unwrap().contains(&token));
        assert!(Auth::open(&dir).unwrap().is_valid(&token), "survives restart");
    }

    #[test]
    fn guessing_is_limited_per_address_and_in_total() {
        let auth = Auth::open(&temp()).unwrap();
        for _ in 0..5 {
            assert_eq!(auth.pair("0", None, PHONE), Err(PairError::Invalid));
        }
        let pin = auth.pin().unwrap();
        assert_eq!(auth.pair(&pin, None, PHONE), Err(PairError::TooMany));
        for i in 0..25u8 {
            assert_eq!(auth.pair("0", None, IpAddr::from([10, 0, 0, i])), Err(PairError::Invalid));
        }
        assert_eq!(auth.pair(&pin, None, IpAddr::from([10, 0, 1, 1])), Err(PairError::TooMany));
        let fresh = auth.new_pin();
        assert!(auth.pair(&fresh, None, PHONE).is_ok());
    }

    #[test]
    fn legacy_tokens_are_imported_once_and_can_be_revoked() {
        let dir = temp();
        std::fs::write(dir.join("agent_tokens.txt"), "old-one\nold-two\n").unwrap();
        let auth = Auth::open(&dir).unwrap();
        assert!(auth.is_valid("old-one") && auth.is_valid("old-two") && !auth.is_valid(""));
        let first = auth.paired()[0].id.clone();
        assert_eq!(auth.revoke(Some(&first)).unwrap(), 1);
        assert!(!auth.is_valid("old-one") && auth.is_valid("old-two"));
        assert_eq!(auth.revoke(None).unwrap(), 1);
        assert!(!Auth::open(&dir).unwrap().is_valid("old-two"), "revoked tokens are not re-imported");
        assert!(dir.join("agent_tokens.txt").exists());
    }

    #[test]
    fn hmac_matches_rfc_4231() {
        assert_eq!(
            hmac(b"Jefe", b"what do ya want for nothing?"),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        assert_eq!(
            hmac(&[0xaa; 131], b"Test Using Larger Than Block-Size Key - Hash Key First"),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
    }

    #[cfg(unix)]
    #[test]
    fn secrets_are_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = temp();
        Auth::open(&dir).unwrap();
        let mode = std::fs::metadata(dir.join("paired.json")).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0);
    }
}
