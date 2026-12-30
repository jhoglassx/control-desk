# Control Desk — Documentação

**Ponto único de documentação do projeto.** Tudo que é spec, guia ou backlog está nesta pasta `docs/`.

**Estado:** agente nativo em alfa para macOS, Windows e Linux/Ubuntu. iOS requer projeto Xcode externo. Veja [architecture.md](architecture.md).

Deck de teclas no celular, no estilo Stream Deck — **Kotlin Multiplatform** (Android + iOS) + **agente desktop** (Rust). O celular controla o computador na rede local: aplicativos, volume, microfone, atalhos, texto, sons, OBS, pedidos HTTP e mais, em perfis que podem ser exportados.

---

## Índice

| Documento | Conteúdo |
|-----------|----------|
| **[instalar.md](instalar.md)** | Instalar, permitir, atualizar e remover, passo a passo |
| **[revisao-1.0.md](revisao-1.0.md)** | Comparação com o Stream Deck, defeitos e plano da 1.0 |
| **[architecture.md](architecture.md)** | Arquitetura e comportamento implementado |
| **[feature-status.md](feature-status.md)** | Catálogo de features implementadas, parciais e futuras |
| **[spec.md](spec.md)** | Especificação: agente, segurança, API e regras do deck |
| **[mobile-app.md](mobile-app.md)** | App do celular: telas, conexão, pareamento e persistência |
| **[Agente](../desktop-agent/README.md)** | Funções por sistema, permissões, uso, pacotes e segurança |
| **[ios-setup.md](ios-setup.md)** | Build e setup iOS |
| **[roadmap.md](roadmap.md)** | Fases de implementação e backlog |

---

## Início rápido (desenvolvedor)

### Requisitos

- JDK 17 ou mais novo; o Gradle usa o JDK 25 e o baixa se faltar
- Android SDK 35 (build Android)
- Rust estável (agente)
- Xcode (build iOS e pacote macOS do agente)

### Comandos

```bash
# Testes unitários
./gradlew :core:domain:jvmTest :core:protocol:jvmTest :core:data:jvmTest :composeApp:testDebugUnitTest

# APK debug
./gradlew :composeApp:assembleDebug

# Agente: testes, execução e pacote macOS
cd desktop-agent
cargo test
cargo run
packaging/macos/build-dmg.sh
```

### Fluxo do produto

1. **Computador:** abrir o agente; ele atende na porta **8741** e mostra o PIN na página local.
2. **Computador:** dar a permissão que o sistema pedir.
3. **Celular:** tocar em **Conectar computador**, buscar na rede ou informar o IP e digitar o PIN de 6 dígitos.
4. **Celular:** montar o deck.

Detalhes: [agente](../desktop-agent/README.md), [mobile-app.md](mobile-app.md).

A busca usa mDNS/Bonjour para preencher nome, host e porta. O PIN expira em 10 minutos e vale para um aparelho; o servidor limita tentativas inválidas.

---

## Estrutura do monorepo

```
core/domain      Use cases, entities, interfaces (Clean Architecture)
core/protocol    DTOs + AgentApiClient
core/data        AgentGatewayImpl (Ktor), WebSocket, persistência JSON
core/testing     Fakes para testes
core/logging     Kermit e Crashlytics Android
composeApp       UI Compose + ViewModels MVI
desktop-agent    Agente nativo em Rust
```

---

## API do agente (v1)

A lista completa está em [spec.md](spec.md#3-api-do-agente).

---

## Persistência

| Onde | Arquivo |
|------|---------|
| Android | `{filesDir}/control_desk_hosts.json` (substituição atômica + recuperação `.bak`; desinstalar apaga o sandbox) |
| App (Android e iOS) | `deck_local_*.json` (perfis só do aparelho), `deck_alternated_*.json` (a vez das teclas que alternam) e `deck_shared_*.json` (cópia dos perfis do computador) |
| App: perfil exportado | `<nome>.controldesk.json`, onde a pessoa escolher; leva tudo do perfil, sem proteção |
| iOS | Documents/`control_desk_hosts.json` |
| Agente | `~/.control-desk/paired.json` (tokens como hash) e `deck.json` (perfis do deck) |

---

## Testes

- **App:** `commonTest` em `core/*` e `composeApp`.
- **Agente:** `desktop-agent/tests/server.rs` cobre o protocolo; `tests/live.rs` usa janelas reais.
- **CI:** o workflow `desktop-agent` testa macOS, Windows e Ubuntu. O app ainda não tem CI.
