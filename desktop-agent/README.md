# Agente nativo (Rust)

Substituto do agente Kotlin em `agent/`, com o mesmo protocolo do app e as mesmas funções no macOS, Windows e Linux/Ubuntu. Estado: **alfa**. O agente Kotlin continua sendo o distribuído.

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
| Câmera: ligar e desligar | ➖ | 🔨 como administrador | 🔨 se o driver permitir |
| Iniciar com o computador | 🔨 | 🔨 | 🔨 |

Os modos de câmera dependem do que cada câmera e driver oferecem. Os atalhos de teclado já existem no agente (`POST /input/hotkey` ou mensagem `hotkey`), mas o app ainda não tem o botão.

Os testes de `tests/live.rs` abrem, focam e fecham janelas reais. O workflow `desktop-agent` está preparado para executá-los no Windows, no X11 e no GNOME/Wayland.

## Permissões

- **macOS:** Acessibilidade, para janelas e atalhos.
- **Windows:** nenhuma. Janelas de programas abertos como administrador só respondem se o agente também estiver como administrador.
- **Ubuntu com Wayland (padrão):** o botão "Permitir" instala uma pequena extensão do GNOME, ativa após sair e entrar na sessão. Em X11 nada é necessário. Outros ambientes em Wayland não são suportados para janelas.

## Uso

```bash
cargo run                      # inicia e abre a configuração em http://127.0.0.1:8741
cargo test                     # testes seguros, não alteram o computador
cargo test --test live -- --ignored   # abre e fecha janelas reais (Windows e Linux)
packaging/macos/build-app.sh   # gera target/ControlDeskAgent.app
```

O agente antigo e o novo usam a porta 8741; para testar lado a lado, use `CONTROL_DESK_PORT=8742`.

## Segurança

- A configuração só responde ao próprio computador, com verificação de `Host` e `Origin`.
- O PIN vale 10 minutos e para um único aparelho. Tokens são guardados como hash e podem ser removidos um a um.
- Celulares já pareados com o agente antigo são importados na primeira execução.
- Títulos de janelas, caminhos, PIN e tokens não vão para o log, que é local e limitado a cerca de 2 MB.
- O tráfego na rede local ainda não é criptografado: use somente em redes confiáveis.

## Organização

`src/agent.rs` contém as regras comuns. `src/platform/mod.rs` define o que cada sistema precisa oferecer; uma função nova só compila quando existe nos três.
