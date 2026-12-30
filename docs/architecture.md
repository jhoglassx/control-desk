# Arquitetura e estado atual

Este documento descreve os módulos e o fluxo; o catálogo por estado está em [feature-status.md](feature-status.md) e as próximas entregas no [roadmap](roadmap.md).

## Módulos

| Módulo | Responsabilidade |
|---|---|
| `composeApp` | Compose Multiplatform, telas Desk/Pair, ViewModels, integração Android/iOS e Koin |
| `core/domain` | Modelos, interfaces de repositório e casos de uso de pareamento/execução |
| `core/protocol` | DTOs serializáveis, cliente HTTP e mensagens WebSocket |
| `core/data` | Gateway HTTP, cliente WebSocket, persistência JSON e construção da grade |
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

Kotlin 2.1.21, Compose Multiplatform 1.8.2, Ktor 3.1.3 e Koin 4.1.0 são versões fixadas em `gradle/libs.versions.toml`. Todos os módulos Kotlin usam toolchain JDK 21. Android: SDK mínimo 26, compile/target 35. O framework estático iOS se chama `ComposeApp`, com targets arm64, simulator arm64 e x64.

## Plataformas

As regras do agente são únicas (`src/agent.rs`); cada sistema implementa as mesmas operações definidas em `src/platform/mod.rs`:

| Sistema | Janelas | Áudio | Câmera |
|---|---|---|---|
| macOS | Acessibilidade e NSWorkspace | CoreAudio | AVFoundation (`native/macos/CameraControl.m`) |
| Windows | Win32 | Core Audio | PnP e DirectShow |
| Linux | X11 ou extensão do GNOME em Wayland | `pactl` | V4L2 |

O OBS é controlado por `src/obs.rs`, igual nos três sistemas: o agente lê porta e senha na configuração do OBS e conecta, só no próprio computador, ao servidor WebSocket dele. O estado é consultado enquanto há celular conectado.

Bloquear e suspender são o passo `system` (`lock` ou `sleep`) de `/deck/run`, com o recurso `system` em `/health`. Cada `src/platform/*.rs` implementa `lock`, `check_suspend` e `suspend`; a suspensão sai 1 s depois da resposta (`suspend_soon` em `src/agent.rs`). Já o temporizador, o cronômetro e a gravação de macro ficam só no app. Detalhes no [README do agente](../desktop-agent/README.md#bloquear-e-suspender).

O mobile projeta as janelas sobre launchers persistentes por aplicativo; títulos e monitores aparecem na seleção. IDs de janela identificam comandos; IDs de launcher identificam ordem e tamanho. Consulte [a revisão de identidade](shortcut-identity-review.md).

Android tem launcher próprio e modo painel. O PIN administrativo fixo `8741` abre as configurações nesse modo; ele é distinto do PIN de seis dígitos do agente e não constitui autenticação do protocolo. iOS contém fontes Swift e `Info.plist`, sem `.xcodeproj` ou `.xcworkspace` no repositório; consulte [ios-setup.md](ios-setup.md).

## Fluxo e transporte

1. O agente escuta em `0.0.0.0:8741` por padrão e anuncia `_controldesk._tcp`. Android (NSD) e iOS (Bonjour) procuram agentes por alguns segundos na tela de pareamento; ao selecionar um resultado, host/porta/nome são preenchidos e o PIN continua sendo digitado pelo usuário. A entrada manual permanece como alternativa.
2. O usuário consulta o PIN localmente e envia `POST /pair`; o agente retorna um token persistente.
3. O app persiste o host e usa HTTP com Bearer para leitura/ações, além de conectar a `/ws?token=…`.
4. O WebSocket recebe snapshots de apps e áudio; comandos usam `id`, e o servidor devolve `ack` ou `error`. A UI aplica estado otimista e reconcilia com o agente.
5. Sem WebSocket conectado, o ViewModel usa polling HTTP. Se o WebSocket estiver desconectado antes de iniciar uma ação, ou a sessão desaparecer antes do envio, o app usa HTTP. Falha de envio ou timeout depois que uma ação começa pelo WebSocket é tratado como resultado não confirmado e não dispara a mesma ação novamente por HTTP; leituras HTTP continuam permitidas para atualizar o estado.

HTTP/WS são usados sem TLS. O PIN expira em 10 minutos e vale para um aparelho; `/pair` limita tentativas por endereço e no total. As rotas `/setup*` só atendem o próprio computador, com verificação de `Host` e `Origin`, e permitem revogar um aparelho ou todos, desconectando suas sessões. Remover um host no mobile remove apenas seus dados locais. Ainda não há expiração de tokens nem TLS. mDNS é apenas descoberta.

## WebSocket

Contrato: `core/protocol/.../AgentWsMessages.kt`. Autenticação é validada ao abrir a sessão. Snapshots iniciais: `apps`, `audio` e, se o OBS estiver ao alcance, `obs`.

| Mensagem do cliente | Payload |
|---|---|
| `launch` / `close` | `launch` / `close` com DTO de app |
| `switch_tab` | `tab` |
| `volume` / `mic` | `volume` / `mic` |

O agente também aceita `ping`, `request_apps`, `browser_open`, `browser_close` e `hotkey`, que o app ainda não envia por WebSocket. O servidor envia `apps`, `audio`, `deck`, `obs`, `health`, `ack`, `error` e `pong`. `deck` avisa que os perfis mudaram; `obs` leva o estado do OBS, vazio quando ele fecha.

Cliente: reconexão após 500 ms; timeout de comando de 2.500 ms (10 s para abrir e fechar apps). Estado `Connected` é definido após o handshake, antes de receber o snapshot autenticado. Respostas de erro falham o comando; pendências são limpas em todos os caminhos de conclusão.

## Dados e operação

Android salva `control_desk_hosts.json` e `control_desk_icon_cache_v2.json` no `filesDir`; iOS usa Documents. Hosts incluem token e botões. O app guarda o token em JSON, sem criptografia. O agente guarda em `~/.control-desk/` apenas o hash de cada token e um log sem títulos de janelas. A grade mobile usa um layout compacto com spans 1×1, 2×1, 2×2 e 1×2, conservando ordem e tamanho por ID persistente do launcher.

Variáveis do agente:

| Variável | Função |
|---|---|
| `CONTROL_DESK_PORT` | Porta; padrão 8741 |
| `CONTROL_DESK_BIND` | Interface de escuta; padrão 0.0.0.0 |
| `CONTROL_DESK_HOME` | Pasta de dados; padrão `~/.control-desk` |

## Identidade e associação de instâncias

O fluxo de publicação é `RunningAppsGridBuilder` → `ApplicationCatalogResolver` / `DockShortcutProjector` → `ShortcutWindowBinder` → aplicação de tamanho/ordem → estado MVI. O catálogo resolve aliases de nome para bundles somente sem ambiguidade. O binder atribui cada janela uma vez, priorizando projeto, favorito genérico e launcher padrão. Tanto o destaque quanto a seleção de instâncias usam essa atribuição.

`WindowSelection` guarda o destino da seleção de foco/fechamento; o ViewModel valida a janela contra a associação atual antes do envio. `AppCommandMapping` produz o mesmo contrato HTTP/WebSocket. O agente reconsulta a identidade de janela antes da ação. Consulte [a revisão de identidade](shortcut-identity-review.md) para migração, testes e limites.

## Controles personalizados no workspace

`PairedHost.controlShortcuts` armazena ações independentes das janelas. A projeção `workspaceButtons` reúne os controles e launchers antes da grade, permitindo aplicar as mesmas preferências de tamanho e organização. `AppLauncherTile` aceita conteúdo de áudio sem criar um segundo mecanismo de arraste. O editor publica intents em `PinnedAppsViewModel`, valida o destino e salva sobre o host mais recente.

Os controles atuais reutilizam comandos autenticados existentes do agente para áudio, aplicativo e navegador. Não há acesso direto do mobile ao dispositivo. A descoberta e as ações por capacidade estão em [device-shortcuts.md](device-shortcuts.md).
