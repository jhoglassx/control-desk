# Control Desk — Documentação

**Ponto único de documentação do projeto.** Tudo que é spec, guia ou backlog está nesta pasta `docs/`.

**Estado:** agente nativo em alfa para macOS, Windows e Linux/Ubuntu. iOS requer projeto Xcode externo. Veja [architecture.md](architecture.md).

Painel remoto estilo Stream Deck — **Kotlin Multiplatform** (Android + iOS) + **agente desktop** (Rust). O celular controla o computador na LAN: deck de teclas (com texto, sons e temporizador), apps, janelas, abas, volume, microfone e câmeras.

---

## Índice

| Documento | Conteúdo |
|-----------|----------|
| **[instalar.md](instalar.md)** | Instalar, permitir, atualizar e remover, passo a passo |
| **[revisao-1.0.md](revisao-1.0.md)** | Comparação com o Stream Deck, defeitos e plano da 1.0 |
| **[architecture.md](architecture.md)** | Arquitetura e comportamento implementado |
| **[feature-status.md](feature-status.md)** | Catálogo de features implementadas, parciais e futuras |
| **[shortcut-identity-review.md](shortcut-identity-review.md)** | Identidade dos launchers, migração, associação exclusiva de janelas e evidências de testes |
| **[device-shortcuts.md](device-shortcuts.md)** | Áudio na grade, cadastro de câmera/dispositivo e contrato de controle pelo agente |
| **[pinned-apps.md](pinned-apps.md)** | Apps fixos, reordenação e projetos/pastas associados |
| **[spec.md](spec.md)** | Especificação geral — agente, API, arquitetura, regras de negócio |
| **[mobile-app.md](mobile-app.md)** | App mobile — telas, ViewModels, pareamento, UX |
| **[interaction-rules.md](interaction-rules.md)** | Interação instantânea — otimista, latência, poll vs toque |
| **[Agente](../desktop-agent/README.md)** | Funções por sistema, permissões, uso, pacotes e segurança |
| **[ios-setup.md](ios-setup.md)** | Build e setup iOS |
| **[roadmap.md](roadmap.md)** | Fases de implementação e backlog |

---

## Início rápido (desenvolvedor)

### Requisitos

- JDK 21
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
2. **Computador:** permitir o controle de janelas, quando o sistema exigir.
3. **Celular:** buscar o computador na rede ou informar o IP, depois inserir o PIN de 6 dígitos.
4. **Celular:** monte o deck; a grade de apps e áudio fica no botão **Apps abertos**.

Detalhes: [agente](../desktop-agent/README.md), [mobile-app.md](mobile-app.md).

A busca usa mDNS/Bonjour para preencher nome, host e porta. O PIN expira em 10 minutos e vale para um aparelho; o servidor limita tentativas inválidas.

---

## Estrutura do monorepo

```
core/domain      Use cases, entities, interfaces (Clean Architecture)
core/protocol    DTOs + AgentApiClient
core/data        AgentGatewayImpl (Ktor client), JSON persistence
core/testing     Fakes para testes
core/logging     Kermit e Crashlytics Android
composeApp       UI Compose + ViewModels MVI
desktop-agent    Agente nativo em Rust
```

---

## API do agente (v1)

A lista completa está em [spec.md](spec.md#5-api-do-agente-protocolo-v1).

---

## Persistência

| Onde | Arquivo |
|------|---------|
| Android | `{filesDir}/control_desk_hosts.json` (substituição atômica + recuperação `.bak`; desinstalar apaga o sandbox) |
| App (Android e iOS) | `deck_local_*.json` (perfis só do aparelho), `deck_alternated_*.json` (a vez das teclas que alternam) e `deck_shared_*.json` (cópia dos perfis do computador) |
| iOS | Documents/`control_desk_hosts.json` |
| Agente | `~/.control-desk/paired.json` (tokens como hash) e `deck.json` (perfis do deck) |

---

## Testes

- **App:** `commonTest` em `core/*` e `composeApp`.
- **UI Android:** `composeApp/src/androidInstrumentedTest`.
- **Agente:** `desktop-agent/tests/server.rs` cobre o protocolo; `tests/live.rs` controla janelas reais.
- **CI:** o workflow `desktop-agent` testa macOS, Windows e Ubuntu. O app ainda não tem CI.
