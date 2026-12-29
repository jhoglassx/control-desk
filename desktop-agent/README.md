# Agente nativo (Rust)

Agente do Control Desk para macOS, Windows e Linux/Ubuntu, com as mesmas funções nos três. Estado: **alfa**.

## Funções por sistema

✅ testado em execução · 🔨 implementado e compilado, ainda não testado em máquina real · ➖ impossível no sistema

| Função | macOS | Windows | Ubuntu |
|---|---|---|---|
| Pareamento, HTTP e WebSocket | ✅ | 🔨 | 🔨 |
| Apps abertos, fixados e instalados, com ícones | ✅ | 🔨 | 🔨 |
| Listar, focar e fechar janelas | 🔨 | 🔨 | 🔨 X11 e GNOME/Wayland |
| Abrir app, projeto ou endereço | 🔨 | 🔨 | 🔨 |
| Volume, microfone e dispositivo padrão | ✅ leitura e volume, 🔨 restante | 🔨 | 🔨 |
| Atalhos de teclado e teclas de mídia | 🔨 | 🔨 | 🔨 |
| Câmera: foco, exposição, balanço de branco | 🔨 | 🔨 | 🔨 com `v4l-utils` |
| Câmera: ligar e desligar | ➖ | 🔨 com confirmação na tela | 🔨 se o driver permitir |
| Iniciar com o computador | 🔨 | 🔨 | 🔨 |
| Atualização com um clique | ✅ troca do app, 🔨 download de versão publicada | 🔨 | 🔨 |

Os modos de câmera dependem do que cada câmera e driver oferecem. Os atalhos de teclado já existem no agente (`POST /input/hotkey` ou mensagem `hotkey`), mas o app ainda não tem o botão.

Os testes de `tests/live.rs` abrem, focam e fecham janelas reais. O workflow `desktop-agent` está preparado para executá-los no Windows, no X11 e no GNOME/Wayland.

## Permissões

- **macOS:** Acessibilidade, para janelas e atalhos.
- **Windows:** nenhuma além da confirmação do instalador, que libera o firewall só para a rede local. Janelas de programas abertos como administrador só respondem se o agente também estiver como administrador.
- **Ubuntu com Wayland (padrão):** o botão instala uma pequena extensão do GNOME e abre a saída da sessão; ela vale no próximo login. Em X11 nada é necessário. Outros ambientes em Wayland não são suportados para janelas.

## Uso

```bash
cargo run                      # inicia e abre a configuração em http://127.0.0.1:8741
cargo test                     # testes seguros, não alteram o computador
cargo test --test live -- --ignored   # abre e fecha janelas reais (Windows e Linux)
packaging/macos/build-dmg.sh   # gera target/ControlDesk-Mac.dmg
```

### Quem tem o agente antigo (1.x) no Mac

Ao abrir o novo em Aplicativos, ele desliga o serviço antigo, que usa a mesma porta, e mantém os celulares pareados. Depois, o usuário pode jogar `ControlDeskAgent.app` no Lixo. Para voltar atrás, renomeie `~/Library/LaunchAgents/com.controldesk.agent.plist.old` para `.plist` e reinicie. Esta troca ainda não foi testada com o agente 1.x real.

Em desenvolvimento, use `CONTROL_DESK_PORT=8742` para rodar os dois lado a lado.

## Publicar uma versão

1. Mude `version` em `Cargo.toml` (ex.: `2.0.0`) e atualize o `Cargo.lock` com `cargo check`.
2. Envie a tag `agent-v2.0.0`. O workflow `desktop-agent` testa, gera os três instaladores e publica. Se um teste falhar, nada é publicado.

Versões com sufixo (`2.0.0-alpha.1`) saem como prévia e não são oferecidas a quem já instalou.

Sem certificado, o Mac bloqueia a primeira abertura e pede Acessibilidade de novo após cada atualização; o Windows mostra um aviso. Para o Mac, crie os segredos `APPLE_CERTIFICATE` (.p12 em base64), `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGN_IDENTITY`, `APPLE_ID`, `APPLE_TEAM_ID` e `APPLE_APP_PASSWORD`.

## Segurança

- A configuração só responde ao próprio computador, com verificação de `Host` e `Origin`.
- O PIN vale 10 minutos e para um único aparelho. Tokens são guardados como hash e podem ser removidos um a um.
- Atualizações vêm só das versões deste repositório, por HTTPS e com SHA-256 conferido, e só são instaladas após o clique no computador.
- Celulares já pareados com o agente antigo são importados na primeira execução.
- Títulos de janelas, caminhos, PIN e tokens não vão para o log, que é local e limitado a cerca de 2 MB.
- O tráfego na rede local ainda não é criptografado: use somente em redes confiáveis.

## Organização

`src/agent.rs` contém as regras comuns. `src/platform/mod.rs` define o que cada sistema precisa oferecer; uma função nova só compila quando existe nos três.
