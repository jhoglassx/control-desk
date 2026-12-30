# Arquitetura e estado atual

Este documento descreve os módulos e o fluxo; o catálogo por estado está em [feature-status.md](feature-status.md) e as próximas entregas no [roadmap](roadmap.md).

## Módulos

| Módulo | Responsabilidade |
|---|---|
| `composeApp` | Compose Multiplatform: deck e pareamento, ViewModels, integração Android/iOS e Koin |
| `core/domain` | Modelos, interfaces de repositório e casos de uso de pareamento/execução |
| `core/protocol` | DTOs serializáveis, cliente HTTP e mensagens do WebSocket |
| `core/data` | Gateway HTTP, cliente WebSocket, persistência JSON e prova de identificação do computador |
| `core/logging` | Kermit e Crashlytics Android |
| `core/testing` | Fakes compartilhados |
| `desktop-agent` | Agente em Rust: servidor HTTP/WebSocket, autenticação e integração com cada sistema |

```mermaid
flowchart LR
  UI[Compose / ViewModels] --> Domain[core/domain]
  UI --> Data[core/data]
  Data --> Protocol[core/protocol]
  Data -- HTTP / WebSocket LAN --> Agent[Agente Rust]
  Agent --> Platform[platform: macOS / Windows / Linux]
```

Kotlin 2.5.0, Android Gradle Plugin 9.5.3, Compose Multiplatform 1.8.2, Ktor 3.1.3 e Koin 4.1.0 são versões fixadas em `gradle/libs.versions.toml`. Todos os módulos Kotlin usam toolchain JDK 25 e geram bytecode 21, que o Android aceita. O Gradle é o 9.9.4. Android: SDK mínimo 26, compile/target 35. O framework estático iOS se chama `ComposeApp`, com targets arm64, simulator arm64 e x64.

## Plataformas

As regras do agente são únicas (`src/agent.rs`); cada sistema implementa as mesmas operações definidas em `src/platform/mod.rs`:

| Sistema | Aplicativos e janelas | Áudio |
|---|---|---|
| macOS | Acessibilidade e NSWorkspace | CoreAudio |
| Windows | Win32 | Core Audio |
| Linux | X11 ou extensão do GNOME em Wayland | `pactl` |

O OBS é controlado por `src/obs.rs`, igual nos três sistemas: o agente lê porta e senha na configuração do OBS e conecta, só no próprio computador, ao servidor WebSocket dele. O estado é consultado enquanto há celular conectado.

O pedido HTTP é o passo `http` de `/deck/run`, com o recurso `http` em `/health`: `src/http.rs`, igual nos três sistemas, envia pelo curl do sistema. O app só monta o pedido. Detalhes no [README do agente](../desktop-agent/README.md#pedido-http). Já exportar, importar e copiar perfis acontece só no app.

Bloquear e suspender são o passo `system` (`lock` ou `sleep`) de `/deck/run`, com o recurso `system` em `/health`. Cada `src/platform/*.rs` implementa `lock`, `check_suspend` e `suspend`; a suspensão sai 1 s depois da resposta (`suspend_soon` em `src/agent.rs`). Já o temporizador, o cronômetro e a gravação de macro ficam só no app. Detalhes no [README do agente](../desktop-agent/README.md#bloquear-e-suspender).

O app tem duas telas, **Deck** e **Pareamento/Configurações**, além da tela **Conectar computador** quando não há nenhum. No Android ele tem modo painel e launcher próprio; o PIN administrativo `8741` protege as configurações e não faz parte do protocolo. iOS contém fontes Swift e `Info.plist`, sem projeto Xcode; ver [ios-setup.md](ios-setup.md).

## Fluxo e transporte

1. O agente escuta em `0.0.0.0:8741` e anuncia `_controldesk._tcp`. Android (NSD) e iOS (Bonjour) procuram agentes no pareamento e quando o computador deixa de responder.
2. `POST /pair` troca o PIN por um token; o app salva o computador.
3. As ações usam HTTP com Bearer (`/deck/run`). O WebSocket `/ws?token=…` só leva avisos do agente ao celular: aplicativos abertos, mudo, OBS e perfis alterados.
4. Sem resposta por 4 s, `ConnectionViewModel` aciona `FindHostUseCase`, que só salva um endereço novo depois de reconhecer o computador por `POST /identify`.

Rotas, mensagens e segurança estão na [especificação](spec.md). HTTP e WebSocket não usam TLS, e os tokens não expiram. mDNS é apenas descoberta.

## Dados e operação

Android grava em `filesDir` e iOS em Documents: `control_desk_hosts.json` (computadores e tokens) e os perfis `deck_*.json`, sem criptografia. O agente guarda em `~/.control-desk/` o hash de cada token, os perfis do computador e um log sem títulos de janelas.

Variáveis do agente:

| Variável | Função |
|---|---|
| `CONTROL_DESK_PORT` | Porta; padrão 8741 |
| `CONTROL_DESK_BIND` | Interface de escuta; padrão 0.0.0.0 |
| `CONTROL_DESK_HOME` | Pasta de dados; padrão `~/.control-desk` |
