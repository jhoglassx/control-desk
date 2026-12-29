# Control Desk — Especificação (regras de negócio e comportamentos)

Documento de referência para reimplementação do zero. Descreve **o que** o produto deve fazer, não apenas o que o código faz hoje.

---

## 1. Visão do produto

**Control Desk** é um painel remoto estilo Stream Deck: o celular (Android/iOS) controla o computador (Mac/PC) via um **agente desktop** na LAN.

| Componente | Função |
|------------|--------|
| **App mobile** (`composeApp`) | UI Compose Multiplatform — grade de apps, volume, mic, pareamento |
| **Agente** (`desktop-agent`) | Servidor HTTP/WebSocket local em Rust + integração com cada sistema |
| **Core** (`core/domain`, `protocol`, `data`) | Use cases, DTOs, gateway HTTP, persistência JSON |

**Princípios v1:**

- Comunicação **HTTP na LAN** (sem nuvem, sem relay).
- Pareamento **PIN** (uso único, expira em 10 minutos) → token Bearer persistido.
- **Sem SQLDelight** na v1 — JSON em disco é suficiente.
- Agente **sem janela**; a configuração é uma página local.

---

## 2. Arquitetura modular

```
core/domain      Use cases, entidades, interfaces (Clean Architecture)
core/protocol    DTOs + AgentApiClient
core/data        AgentGatewayImpl, JsonHostPreferences, grid builder
core/testing     Fakes para testes
composeApp       UI Compose + ViewModels (MVI)
desktop-agent    Agente em Rust: regras comuns + platform por SO
```

**Fluxo de dados:** Mobile → `AgentApiClient` → Agente → `Platform` → SO.

---

## 3. Agente desktop

Uso, permissões, variáveis e pacotes estão no [README do agente](../desktop-agent/README.md). Regras de negócio:

1. Todas as funções existem em macOS, Windows e Linux/Ubuntu; diferenças só quando o sistema ou o driver não permite.
2. Uma instância por porta (`8741` por padrão), anunciada em `_controldesk._tcp`. Falha no mDNS não impede o agente de rodar.
3. A página local mostra PIN, endereços, permissões, aparelhos conectados e início automático.
4. Dados em `~/.control-desk/`: `paired.json` (tokens como hash) e `agent-native.log`. Títulos de janelas, caminhos, PIN e tokens não vão para o log.

---

## 4. Pareamento e segurança

### 4.1 PIN

| Regra | Detalhe |
|-------|---------|
| Formato | 6 dígitos |
| Validade | 10 minutos e um único aparelho |
| Tentativas | 5 inválidas por endereço e 30 no total em 5 minutos |
| Múltiplos dispositivos | Um token por aparelho, revogável individualmente |

### 4.2 Fluxo de pareamento (mobile)

1. Usuário pode buscar computadores por mDNS/Bonjour e selecionar resultado, ou preencher **nome**, **host** e **porta** manualmente; em ambos os casos informa **PIN**
2. App valida: nome e host não vazios; porta inteiro; PIN ≥ 4 caracteres (agente usa 6)
3. `GET /health` — teste de conectividade
4. `POST /pair` com `{ "pin": "..." }`
5. Sucesso → salva `PairedHost` + token em JSON
6. **ID do host** = `"$host:$port"` — re-parear mesmo IP/porta **atualiza** o token

**Defaults no formulário:**

- Host: `10.0.2.2` (emulador)
- Porta: `8741`

### 4.3 Autenticação HTTP

| Rota | Auth |
|------|------|
| `GET /health`, `POST /pair` | Públicas |
| `/` e `/setup*` | **Somente o próprio computador**, com verificação de `Host` e `Origin` |
| Todas outras | Bearer token → `401` se inválido |

**PIN inválido:** `401` + `{ ok: false, message: "Invalid PIN" }`
**Setup remoto:** `403 Forbidden`

`429 Too Many Requests` indica limite de tentativas; aguarde cinco minutos.

### 4.4 Remover host no mobile

- Remove entrada do JSON local
- **Não revoga** o token no agente; a revogação é feita na página local do agente

### 4.5 Postura de segurança v1

| Aspecto | Estado v1 |
|---------|------------|
| Transporte | HTTP (sem TLS) |
| Alcance | Bind `0.0.0.0` — acessível na LAN |
| PIN | Uso único; expira 10 minutos após geração |
| Limite de pareamento | 5 falhas por endereço e 30 no total em 5 minutos |
| Revogação de token | Por aparelho ou de todos, na página local; desconecta as sessões |
| Android cleartext | `usesCleartextTraffic=true` |
| iOS ATS | `NSAllowsArbitraryLoads=true` |

### 4.6 Mensagens de erro (mobile)

| Situação | Mensagem |
|----------|----------|
| `401` | "Sessão expirada. Vá em + Parear, use o PIN do agente e pareie o PC de novo..." |
| Conexão recusada | "Agente offline. Abra o Control Desk no computador." |

---

## 5. API do agente (protocolo v1)

### 5.1 Endpoints implementados

| Método | Rota | Auth | Comportamento |
|--------|------|------|---------------|
| GET | `/health` | Não | `ok`, `version`, `os`, `features`, `accessibilityEnabled` |
| POST | `/pair` | Não | PIN → `token` |
| WS | `/ws?token=…` | Token | Snapshots, eventos e comandos; ver [architecture.md](architecture.md#websocket) |
| GET | `/apps/running?icons=0\|1` | Bearer | Janelas e apps fixados, mesmo fechados |
| GET | `/apps/installed` | Bearer | Apps instalados, com ícone |
| POST | `/apps/launch` | Bearer | Abrir app/projeto ou focar janela |
| POST | `/apps/close` | Bearer | Fechar a janela ou encerrar o app |
| POST | `/files/browse` | Bearer | Navegar pelas pastas do usuário |
| POST | `/browser/open` | Bearer | Abrir URL `http`/`https` |
| POST | `/browser/close` | Bearer | Fechar navegador |
| POST | `/browser/tabs/switch` | Bearer | Próxima, anterior ou aba visível pelo título |
| GET | `/system/audio` | Bearer | Volume, mute e nível do microfone |
| POST | `/system/volume` | Bearer | Ajustar volume |
| POST | `/system/mic` | Bearer | Ajustar microfone |
| POST | `/input/hotkey` | Bearer | Atalho de teclado ou tecla de mídia (`{"keys":"primary+shift+m"}`) |
| GET | `/devices` | Bearer | Catálogo de dispositivos |
| POST | `/devices/actions` | Bearer | Ação confirmada em um dispositivo |
| GET | `/setup`, `/setup/health`, `/setup/devices`, `/setup/paired` | Local | Estado, PIN, diagnóstico e aparelhos |
| POST | `/setup/new-pin`, `/setup/revoke`, `/setup/revoke-tokens`, `/setup/window-access`, `/setup/camera-access`, `/setup/autostart` | Local | Ações da página de configuração |

### 5.2 DTOs principais

Ver `core/protocol/.../AgentDtos.kt`.

**AppLaunchRequest:** `target`, `targetType` (default `appName`), `windowTitle?`, `windowIndex?`, `windowNumber?`, `bundlePath?`, `projectPath?`, `pid?`, `axWindowIndex?`, `stableWindowId?`

**AppCloseRequest:** `target`, `targetType` (default `appName`), `pid?`, `windowTitle?`, `axWindowIndex?`, `windowCount?`, `stableWindowId?`

**BrowserTabSwitchRequest:** `browser`, `action` (`next`/`prev`/`select`), `value?`, `windowIndex?`

**VolumeRequest:** `level?`, `delta?`, `mute?`

**MicRequest:** `mute?`, `toggle` (default `false`), `level?`

**RunningAppInfo:** `name`, `appName`, `windowTitle`, `windowIndex`, `axWindowIndex`, `windowNumber`, `iconBase64`, `isActive`, `isVisible`, `browserWindowIndex`, `isBrowserTab`, `monitorIndex`, `isDockPinned`

---

## 6. Regras comuns de execução

- **Janelas:** foco e fechamento revalidam ID e PID. Janela ausente ou ambígua gera erro; outra nunca é escolhida no lugar.
- **Encerrar app:** só sem identidade de janela. Processos essenciais do sistema são bloqueados.
- **Ordenação:** apps fixados primeiro, na ordem do sistema; os demais depois. Ficar ativo só muda o destaque.
- **Labels:** títulos pertencem à janela; o grid usa launchers persistentes.
- **Áudio:** níveis de 0 a 100. Ajustar o nível desativa o mute. Sem mute nativo no microfone, usa o nível 0 e restaura o anterior.
- **Navegador:** `chrome`, `safari`, `firefox`, `edge`.

As APIs usadas em cada sistema estão em [architecture.md](architecture.md#plataformas).

---

## 7. App mobile

**Documento completo:** **[mobile-app.md](mobile-app.md)** — telas, ViewModels, polling, mixer, pareamento, persistência, Android/iOS.

Resumo:

| Área | Regra principal |
|------|-----------------|
| **Navegação** | Desk (padrão) ↔ Pair; após parear → `refreshHosts()` |
| **Desk vazio** | CTA "Parear computador" |
| **Desk ativo** | Topbar + grade de tiles (Volume, Mic, apps) |
| **Pair** | Nome, IP, porta, PIN; defaults `10.0.2.2` / `8741` |
| **Sincronização** | WebSocket preferencial; fallback HTTP apps 150 ms / áudio 300 ms; burst 80 ms |
| **Clique app** | Foco otimista + `REMOTE_LAUNCH` ou `REMOTE_BROWSER_TAB` |
| **Toque longo no app** | Fecha a janela (`POST /apps/close`); com várias instâncias, oferece seleção. O launcher conserva tamanho e posição |
| **Mixer** | Knobs Volume/Mic: giro 0–100, toque mute |
| **Persistência** | `control_desk_hosts.json` (Android/iOS); token no JSON |
| **Remover host** | Só local; não revoga token no agente |
| **Interação** | Instantânea na UI (otimista); ver [interaction-rules.md](interaction-rules.md) |

---

## 7.1 Interação instantânea

Todas as ações do usuário (tocar app, volume, mic) devem ter **feedback visual imediato** (< 100 ms). A rede confirma em background; erro reverte o estado otimista.

Documento completo: **[interaction-rules.md](interaction-rules.md)**.

## 8. Persistência

### 8.1 Hosts pareados

| Plataforma | Arquivo | Diretório |
|------------|---------|-----------|
| Android | `control_desk_hosts.json` | `filesDir` |
| iOS | `control_desk_hosts.json` | Documents |

**Conteúdo por host:** `id`, `name`, `host`, `port`, `osType`, `sortOrder`, **token**, `buttons[]`

### 8.2 Cache de ícones

`control_desk_icon_cache_v2.json` (mesmos diretórios por plataforma).

### 8.3 Tokens do agente

`~/.control-desk/paired.json` — somente o hash de cada token, com acesso restrito ao usuário.

---

## 9. Emulador e celular físico

| Contexto | IP no app |
|----------|-----------|
| Emulador Android no computador | `10.0.2.2` |
| Celular na mesma Wi‑Fi | IP LAN do computador |

---

## 10. Testes e CI

| Área | Onde |
|------|------|
| Agente | `desktop-agent/tests/` e testes em `desktop-agent/src/` |
| Domain | `core/domain/src/commonTest/` |
| Protocol | `core/protocol/src/commonTest/` |
| Android UI | `composeApp/src/androidInstrumentedTest/` |
| E2E Maestro | Não presente neste checkout |
| CI | `.github/workflows/desktop-agent.yml` (só o agente) |

**Contrato mínimo (testes):** health ok; pair funciona; rotas protegidas 401 sem token, 200 com token.

---

## 11. Fora de escopo (v1)

- Relay/nuvem/VPN integrada
- SSH fallback
- Sync de layouts entre celulares
- Wake-on-LAN, mouse remoto, streaming
- HTTPS na LAN (roadmap v1.1+)
- Loja de plugins

---

## 12. Débito técnico conhecido

| Item | Problema |
|------|----------|
| mDNS no mobile | Requer validação em redes e dispositivos reais |
| Bandeja/barra de menus | O agente ainda não tem ícone |

---

## 13. Referências

| Documento | Conteúdo |
|-----------|----------|
| [interaction-rules.md](interaction-rules.md) | **Interação instantânea** — otimista, latência, poll vs toque |
| [mobile-app.md](mobile-app.md) | **App mobile** — regras completas Android/iOS |
| [Agente](../desktop-agent/README.md) | Uso, permissões e segurança |
| [ios-setup.md](ios-setup.md) | Build iOS |
| [roadmap.md](roadmap.md) | Backlog e fases |
| [README.md](README.md) | Índice central da documentação |
