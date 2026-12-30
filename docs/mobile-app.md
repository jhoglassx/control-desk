> O transporte preferencial é WebSocket; consulte [architecture.md](architecture.md).

# Control Desk — App mobile (Android / iOS)

Regras de negócio e comportamentos esperados do **composeApp**.  
Especificação geral do projeto: **[spec.md](spec.md)**.  
Interação instantânea: **[interaction-rules.md](interaction-rules.md)**.

---

## 1. Visão

O app mobile é o **painel remoto**: pareia com o agente desktop na LAN, mostra o deck de teclas e controla apps, janelas e áudio.

| Plataforma | Stack |
|------------|-------|
| Android + iOS | Kotlin Multiplatform + Compose Multiplatform |
| Arquitetura | MVI (ViewModel + `StateFlow`) + Clean Architecture (`core/domain`, `core/data`) |
| DI | Koin (`AppModule`) |
| HTTP | Ktor client via `AgentApiClient` / `AgentGatewayImpl` |

**Fora de escopo v1:** pareamento por QR, editor drag-and-drop, sync na nuvem.

---

## 2. Navegação e telas

Na tela Pair, “Buscar computador na mesma rede” executa descoberta mDNS (NSD no Android, Bonjour no iOS) por até oito segundos. Selecionar um agente preenche nome, host e porta; o usuário ainda informa o PIN de conexão temporário exibido no computador. No modo painel, o cartão de primeira configuração informa que o PIN administrativo inicial do app é `8741`, explica quando será pedido e diferencia os dois PINs. A entrada manual continua disponível.

Definida em `App.kt` — enum `AppScreen { Deck, Desk, Pair, PinnedApps }`.

| Tela | Composable | Entrada |
|------|------------|---------|
| **Deck** | `DeckScreen` | Padrão ao abrir o app, com computador pareado |
| **Desk** (apps) | `DeskScreen` | Botão **Apps abertos** do deck; também é a tela quando não há computador pareado |
| **Pair** | `PairHostScreen` | Ação de configurações/hosts ou CTA no estado vazio |
| **PinnedApps** | `PinnedAppsScreen` | Botão **+** na Desk |

**Transições:**

- Deck ↔ Desk: **Apps abertos** / **Abrir deck**
- Deck → Pair: **Configurações**
- Desk → Pair: `onPairHost` / `onManageHosts`
- Desk → PinnedApps: `onManagePinnedApps`
- Pair → tela de origem (Deck ou Desk): `← Voltar` ou após pareamento bem-sucedido
- Após parear: `deskViewModel.refreshHosts()` + volta à tela de origem
- Voltar do sistema: sai da pasta aberta no deck
- No modo painel, **Configurações** pede o PIN administrativo

**Persistência de navegação:** `rememberSaveable` mantém a tela atual na rotação (se aplicável).

---

## 2.1 Tela Deck (`DeckScreen`)

`DeckViewModel` (MVI: `DeckUiState` + `DeckIntent`) cuida dos perfis do computador selecionado.

| Elemento | Comportamento |
|----------|---------------|
| Topo | Nome do perfil (menu para trocar, configurar ou criar perfil e, com vários computadores, trocar de computador), **Apps abertos**, **Editar deck** e **Configurações**. Dentro de pasta, seta para sair |
| Grade | 6, 8, 15, 24 ou 32 teclas; deslizar troca de página, com pontos indicando a posição |
| Toque | Executa as ações de tocar, com indicador na tecla e vibração; erro aparece em aviso |
| Toque duplo e segurar | Executam as ações próprias de cada gesto. Só a tecla com toque duplo espera o segundo toque, por isso o toque simples dela demora um instante |
| Alternar a cada toque | Chave no editor. A aba **2ª vez** tem ações, título, imagem e cor próprios. A tecla só troca de vez se o toque funcionou; cada celular guarda a sua vez, sem ler o estado do computador |
| Ação aleatória | Com duas ou mais ações em um gesto, a chave **Sortear uma ação**: cada toque faz só uma delas, sem contar as pausas; a mesma pode sair duas vezes seguidas |
| OBS | A ação **OBS: gravar, transmitir, cenas** pede primeiro o que fazer e, para cena, áudio ou fonte, qual (a lista vem do computador). A tecla mostra cena atual, gravando, gravação pausada, ao vivo, mudo ou ligada (câmera virtual), pela conexão WebSocket |
| Imagem própria | **Usar uma imagem** abre o seletor de fotos do sistema (o app não vê as outras). A imagem é recortada em quadrado de 192 px, fica parada e é guardada no perfil |
| Perfil que acompanha o app | Em **Configurar este perfil** > **Aparecer junto com um aplicativo**. Fora desses apps, volta o último perfil escolhido. Não muda durante a edição ou com uma caixa de configuração aberta, nem sem janela de app em uso (por exemplo, na área de trabalho). Precisa da conexão WebSocket. No Windows, prefira escolher o app em **Abertos agora**: nomes do Menu Iniciar podem ser diferentes do programa em execução |
| Editar | Toque abre o editor da tecla; segurar pega a tecla e o próximo toque escolhe a nova posição, na mesma página ou pasta. Adiciona e remove páginas |
| Editor | Título, emoji, cor, ícone do app, ações separadas em **Tocar**, **Toque duplo** e **Segurar** (subir e remover) e remover tecla. Remover uma tecla de pasta apaga o conteúdo |
| Mudo | A tecla de mudo do volume ou do microfone fica destacada quando está mudo (considera a primeira ação que não é pausa) |
| Temporizador | A tecla mostra o tempo. Tocar inicia ou pausa; segurar zera, se não houver ações de segurar. Ao terminar, o aviso **Tempo esgotado** aparece em qualquer tela e o alarme toca por até 1 minuto, até tocar em **Parar**. O alarme só é garantido com o app aberto; no iPhone, a chave de silencioso pode calar o som |
| Cronômetro | A tecla mostra o tempo contado. Tocar inicia ou pausa; segurar zera, se não houver ações de segurar. Um temporizador ou cronômetro por tecla |
| Gravar macro | Na escolha da ação, **Gravar macro: usar as teclas do deck**. Uma barra mostra quantas ações foram gravadas, com **Cancelar** e **Concluir**; as teclas usadas funcionam de verdade. As ações vão para a tecla que estava em edição, com as pausas entre os toques (até 5 s cada, 30 s no total, 50 ações); falta **Salvar**. Pastas, páginas, perfis, temporizador e cronômetro funcionam, mas não são gravados. Não grava o teclado nem o mouse do computador, por decisão |
| Bloquear ou suspender | **Bloquear a tela** ou **Suspender o computador**; suspender precisa ser a última ação. O editor avisa que o celular não acorda o computador |
| Deck vazio | **Criar deck**: começa com teclas de música, volume e microfone, com 15 posições |

**Ações:** abrir aplicativo, fechar aplicativo, abrir site, atalho de teclado ou mídia, digitar texto, tocar som no computador, parar todos os sons, OBS, bloquear ou suspender, temporizador, cronômetro, volume, microfone, trocar saída de áudio, trocar microfone, pausa entre ações, pasta, próxima página, página anterior e trocar de perfil.

**Texto e som:** o texto é guardado sem proteção (o editor avisa para não usar em senhas). O som é escolhido entre os arquivos mp3 e wav da pasta do usuário no computador; repetir a ação com o mesmo arquivo para o som.

**Onde o perfil fica:** **No computador** (todos os aparelhos usam o mesmo, atualizado na hora) ou **Só neste aparelho**. Dá para mover em "Configurar este perfil". Sem conexão, aparece a última cópia dos perfis do computador; mudanças neles não são salvas. Se outro aparelho salvou antes, a mudança é recusada e a versão atual aparece.

**Agente antigo (sem `/deck`):** perfis só no aparelho, e as teclas que agem no computador só funcionam depois de atualizar o agente.

Regras completas em [spec.md](spec.md#72-deck).

---

## 3. Tela Desk (`DeskScreen`)

### 3.1 Estado vazio (sem hosts pareados)

Componente: `EmptyDeskState`

| Elemento | Texto / ação |
|----------|----------------|
| Título | "Conecte seu computador" |
| Descrição | Pareie Mac, Windows ou Linux… |
| CTA | **Parear computador** → navega para Pair |

**Regra:** não exibe header, grade nem mixer.

### 3.2 Com hosts pareados

Layout estilo Steam Deck, com tiles quadrados. Deitado (`maxWidth > maxHeight`) usa tiles maiores e omite o título da seção.

- **WorkspacePanel** ocupa a área principal com Volume, Mic e os apps.
- **DeskHeader** é um conjunto flutuante e transparente no canto inferior direito, com o nome/status do host e os controles próximos, sem reservar uma faixa do layout.
- A grade mantém espaço rolável ao final para o controle flutuante não esconder o último card.

Com **mais de um PC pareado**, um gesto horizontal no conteúdo seleciona outro host, mantendo o painel de host no canto inferior direito.

**Snackbar:** exibe `uiState.feedback` (erros de ação ou carga); `clearFeedback()` após mostrar.

### 3.3 DeskHeader

Conjunto flutuante no canto inferior direito, sem fundo opaco:

| Elemento | Comportamento |
|----------|---------------|
| Dot + nome do host | Status (Online / Sincronizando / Re-parear) |
| IP:porta | Linha menor, monospace |
| **Configurações** | Abre Pair para gerenciar hosts |
| **+** | Abre a tela dedicada de apps fixos |
| **Abrir deck** | Volta ao deck |

**Chips de host:** removidos. Com `hosts.size > 1`, um gesto horizontal no conteúdo seleciona outro host; os pontos abaixo das ações indicam a página.

| Condição | Dot | Label |
|----------|-----|-------|
| `isLoadingApps` | Amarelo (`Warning`) | "Sincronizando" |
| Host ok | Verde (`Live`) | "Online" |
| Sem sessão | Amarelo | "Re-parear" |
| Outro | Cinza | "Offline" |

**Chip de OS no switcher:** MAC / WIN / LIN / PC (`osShortLabel`).

### 3.4 WorkspacePanel — grade de apps

**Seção:** "Apps no Mac" (subtitle dinâmico).

**Layout:** grade adaptativa (`LazyVerticalGrid`) com cards de dimensões iguais e espaçamento uniforme. Tiles quadrados (`aspectRatio(1f)`). Primeiros itens: **Volume** e **Mic**. O ícone acompanha o tamanho do card; o texto pode ocupar até duas linhas. Pull-to-refresh atualiza apps sem deixar um indicador preso na tela.

**Subtitle:** `{N} apps · {focused} em uso · M1: n · M2: n · {dock} na Dock · {hidden} ocultos`

### 3.5 Tile de app (`AppLauncherTile`)

| Estado | Borda | Extra |
|--------|-------|--------|
| **Em uso** | Azul 3dp + glow | Badge M{n} no canto |
| **Visível** | Verde 2dp | Badge M{n} no canto |
| **Dock (fechado)** | Cinza 1dp, alpha 0.7 | Sem badge de monitor |
| **Oculto** | Cinza 1dp, alpha 0.45 | Badge M{n} no canto |

**Monitor:** `M1` / `M2` é badge suspenso no canto superior direito, **dentro** do card (overlay, fora da pilha de conteúdo). Apps só da Dock (`monitorIndex=0`) não mostram badge.

**Texto:** o launcher padrão pode refletir o título da janela associada, com nome do app como fallback; favoritos preservam sua configuração. Várias janelas do mesmo aplicativo permanecem em um launcher, com seleção de instância por título e monitor. O ícone real do `.app` identifica o programa.

Landscape (`compact`): ícone, título da janela e badge M{n}.

**Clique:** `onAppClick(button)` → `DeskViewModel.onButtonClick` (abre/foca).

**Toque longo:** `onAppClose(button)` → `DeskViewModel.onAppClose`; seleciona a instância quando há várias e fecha a janela identificada. O launcher conserva posição e tamanho. Controles de dispositivo não fecham processos por esse gesto.

### 3.6 Controles de áudio e dispositivos

`ControlShortcut` persiste os controles por host. `workspaceButtonsFor` reúne controles e apps na mesma grade; `AppLauncherTile` fornece o card e gestos de edição, com `AudioShortcutContent` para os knobs. Microfone e saída podem ser movidos, redimensionados, renomeados e removidos. Giro horário aumenta; anti-horário diminui; toque muta. Em edição, o card captura arraste para reorganizar.

O cadastro MVI aceita ações de câmera/dispositivo por aplicativo ou URL, sempre executadas pelo agente. O editor oferece dispositivos e ações retornados pelo agente. As capacidades e limitações por sistema estão descrita em [device-shortcuts.md](device-shortcuts.md).

| Tile | Ação |
|------|------|
| Giro Volume | `onVolumeLevelChange` (nível 0–100, unmute) |
| Soltar Volume | `onVolumeAdjustFinished` (envia nível absoluto) |
| Toque Volume | `onVolumeKnobClick` (mute) |
| Giro Mic | `onMicLevelChange` (input 0–100) |
| Soltar Mic | `onMicAdjustFinished` |
| Toque Mic | `onMicKnobClick` (mute; unmute restaura último nível) |

**Regras de negócio (ViewModel):**

| Ação | API | Detalhe |
|------|-----|---------|
| Giro / soltar volume | `POST /system/volume` | `level` absoluto; unmute implícito; fila do último valor (não cancela HTTP) |
| Mute volume | `POST /system/volume` | `mute=true/false`; se unmute, envia `level` atual |
| Giro / soltar mic | `POST /system/mic` | `level` de input; 0 = mudo |
| Mute mic | `POST /system/mic` | `mute=true` ou `level` restaurado |

**Otimista:** mute volume/mic atualiza UI antes da resposta; **reverte** em falha.

**`armAudioHold()`:** bloqueia poll de áudio por 500 ms durante ajuste e 1.200 ms após finalizar após interação do usuário.

---

## 4. Tela Pair (`PairHostScreen`)

### 4.1 Formulário "Adicionar PC"

| Campo | Default | Validação |
|-------|---------|-----------|
| Nome | vazio | obrigatório |
| IP / hostname | `10.0.2.2` | obrigatório |
| Porta | `8741` | inteiro válido |
| PIN | vazio | ≥ 4 caracteres (agente usa 6) |
| Tipo SO | `MACOS` | chips: MACOS, WINDOWS, LINUX |

**Card de ajuda IP:**

- Emulador Android no Mac → `10.0.2.2`
- Celular físico → IP LAN do Mac (janela do agente)
- **Não** usar `127.0.0.1` no emulador/celular

### 4.2 Fluxo de pareamento

1. Validação local (`PairHostViewModel.pair`)
2. `GET /health` (via `PairHostRemoteImpl`)
3. `POST /pair` com PIN
4. Salva `PairedHost` + token em JSON
5. `id = "$host:$port"` — **re-parear mesmo IP/porta atualiza token**
6. `sortOrder = quantidade atual de hosts`
7. `onPaired()` → refresh Desk + volta

**Erro:** mensagem em vermelho no formulário.  
**Sucesso:** limpa nome e PIN; mensagem verde (antes de navegar).

### 4.3 Lista "PCs pareados"

- Lista todos os hosts com `HostChip`
- **🗑** → `removeHost(hostId)` — remove só do JSON local (**não** revoga no agente)

---

## 4.1 Interação instantânea (requisito)

**Todas** as interações do usuário devem parecer locais. Detalhes em **[interaction-rules.md](interaction-rules.md)**.

Resumo:

- Toque na grade → tile **Em uso** na hora (otimista); HTTP em paralelo
- Toque longo no tile → app some da grade na hora; `POST /apps/close` em paralelo
- Mixer → slider/mute/mic mudam na hora; poll de áudio pausado durante uso
- Troca de host → cache imediato, sem grade vazia
- Poll HTTP (apps 150 ms / áudio 300 ms, sem WebSocket) só sincroniza fundo; **nunca** é o primeiro feedback do toque
- Erro → snackbar + revert do otimista; sucesso não exige modal

---

## 5. DeskViewModel — estado e ciclo de vida

### 5.1 `DeskUiState`

| Campo | Uso |
|-------|-----|
| `hosts` | Lista pareada |
| `selectedHostIndex` | Host ativo |
| `buttons` | Tiles da grade |
| `isExecuting` | Ação em andamento |
| `isLoadingApps` | Carga / refresh manual |
| `volumeLevel`, `volumeMuted`, `micMuted` | Mixer |
| `listHint` | Hint quando lista vazia ou erro |
| `feedback` | Snackbar (erro de ação) |

### 5.2 Escopo dos jobs

Todos os jobs da tela usam o escopo padrão `viewModelScope`, cancelado quando o ViewModel sai do ciclo de vida. O construtor aceita um escopo opcional apenas para permitir que testes forneçam `runTest.backgroundScope`; assim o relógio virtual controla o polling sem esperar que um job periódico termine. Os testes drenam apenas o trabalho pronto com `runCurrent()` e o runner cancela o escopo de background ao final.

### 5.3 Inicialização

1. Carrega `iconCache` de `RunningAppIconCache`
2. Observa `hostPreferences.observeHosts()`
3. Se hosts vazios → limpa estado, para polling
4. Se há hosts → `loadHost()` para índice selecionado

### 5.4 `loadHost()` — sequência

1. Se sem cache e `showLoading` → `isLoadingApps = true`
2. Se tem cache → delay `HOST_SWITCH_SETTLE_MS` (0 ms) antes de atualizar
3. **Paralelo:** `loadRunningApps(includeIcons=false)` + `fetchAudio()`
4. Publica apps rápidos → `isLoadingApps = false`
5. Se faltam ícones → segunda carga `includeIcons=true` com `preferMerge=true`; ícones que chegam depois também invalidam a assinatura do WebSocket para atualizar a grade conectada.
6. `startAutoRefresh()` — polling contínuo

### 5.5 Cache por host

| Cache | Conteúdo |
|-------|----------|
| `buttonsCache` | Lista de `GridButton` |
| `audioCache` | volume, mute, mic |
| `listHintCache` | hint da lista |
| `iconCache` (memória + disco) | base64 por `buttonId` |

**Troca de host:** restaura cache imediatamente; recarrega em background se necessário.

### 5.6 Timers

| Constante | Valor | Uso |
|-----------|-------|-----|
| `AUTO_REFRESH_MS` | 150 ms | Poll apps (ícones do cache do agente) |
| `AUDIO_REFRESH_MS` | 300 ms | Poll áudio (job separado da lista de janelas) |
| `AUDIO_DRAG_HOLD_MS` | 500 ms | Bloqueia fetch áudio após ajuste do usuário |
| `BURST_REFRESH_MS` | 80 ms | Intervalo burst HTTP após clique quando o WebSocket está desconectado |
| `BURST_REFRESH_COUNT` | 3 | Repetições do burst |
| `PINNED_FOCUS_MAX_MS` | 1200 ms | Timeout highlight otimista |
| `ACTIVE_CONFIRM_POLLS` | 1 | Aceita o app ativo no primeiro poll |
| `HOST_SWITCH_SETTLE_MS` | 0 ms | Após trocar host |
| `MISSING_ICON_CHECK_EVERY` | 5 ticks | Check ícones faltando; loop 150 ms sem WS / 5 s com WS |

### 5.7 Clique em botão (`onButtonClick`)

1. Resolve o launcher e suas janelas na associação atual. Com várias instâncias, publica `WindowSelection` no estado MVI.
2. Valida novamente a janela escolhida; se desapareceu, informa erro sem substituir por outra.
3. Aplica foco otimista e envia o comando pelo transporte disponível, usando `AppCommandMapping`.
4. Atualiza os dados após a ação. Timeout após envio não causa repetição automática por HTTP.
5. O catálogo e as preferências de layout permanecem independentes do estado de execução.

### 5.7.1 Encerrar janela

O launcher permanece no grid. Com várias instâncias, o estado MVI oferece a lista de janelas com título/monitor; a escolha envia ID Quartz e PID por HTTP ou WebSocket. O agente revalida a janela antes de usar Accessibility. Fechar a última janela deixa o launcher inativo, com a mesma identidade e layout. Erros de resolução/execução aparecem no feedback.

### 5.8 Identidade e estado ativo

`DockShortcutProjector` associa janelas a `PairedHost.applicationShortcuts`. O ID do launcher permanece através de mudanças de título, índice, PID e ID Quartz. `appOrder`, `appGridPositions` e `appTileSizes` são lidos por esse ID; favoritos usam seu ID próprio. Não há reconciliação contínua de posição por título/PID.

O agente informa a janela ativa e o monitor. A seleção pode mostrar várias janelas do mesmo app sem acrescentar cards à grade. Abas de navegador não substituem as janelas nativas na seleção do launcher. Detalhes e limitações estão em [shortcut-identity-review.md](shortcut-identity-review.md).

### 5.9 Snapshots e ícones

O merge conserva ícones de itens presentes quando a atualização não inclui ícones. Um snapshot vazio limpa o estado de execução; o catálogo persistido mantém os launchers inativos. Ícones recebidos ficam associados ao catálogo para apresentação após o app fechar.

### 5.10 Falha ao carregar apps

Com cache, a UI conserva os launchers e exibe a falha. Após reiniciar sem conexão, o catálogo persistido também é restaurado, sem atribuir estado de janela ativa. Sem catálogo ou favoritos, a tela mostra o erro e o fluxo de pareamento disponível.

### 5.11 Hint lista vazia

```
Nenhuma janela detectada. No computador, abra o Control Desk e permita o controle de janelas.
```

---

## 6. Geração de botões (`RunningAppsGridBuilder`)

Executado no **data layer**, consumido pelo ViewModel.

| Tipo | ActionType | Payload |
|------|------------|---------|
| Janela normal | `REMOTE_LAUNCH` | `target`, `targetType=appName`, `windowTitle?`, `windowNumber?`, `windowIndex?` |
| Aba Chrome | `REMOTE_BROWSER_TAB` | `target` (nome do app), `browser=chrome`, `action=select`, `value`, `windowIndex?` |
| App só na Dock | `REMOTE_LAUNCH` | `target`; `isDockPinned=true`; id `app-{nome}-dock` |

**Ordenação:** posição na Dock (`dockIndex`); apps não fixados depois, por nome. Foco **não** muda a posição do tile.

**Identidades distintas:** o launcher usa `ApplicationShortcut.id`, persistido por host. O runtime usa ID Quartz quando disponível e identificadores temporários de fallback. PID, título e índice AX não são chaves de tamanho/ordem. `ApplicationCatalogResolver` promove aliases não ambíguos ao bundle e consolida duplicatas antigas; `ShortcutWindowBinder` atribui cada janela uma vez, com prioridade projeto → favorito genérico → launcher padrão.

**Grid lógica:** `row = index/3`, `col = index%3` (para futuro editor; UI usa adaptive grid).

---

## 7. Execução de ações (`ExecuteGridButtonUseCase`)

| ActionType | Endpoint | Payload obrigatório |
|------------|----------|---------------------|
| `REMOTE_LAUNCH` | `POST /apps/launch` | `target` |
| `REMOTE_CLOSE` | `POST /apps/close` | `target` |
| `REMOTE_BROWSER_OPEN_SITE` | `POST /browser/open` | `url` |
| `REMOTE_BROWSER_CLOSE_APP` | `POST /browser/close` | — |
| `REMOTE_BROWSER_TAB` | `POST /browser/tabs/switch` | — |
| `REMOTE_VOLUME` | `POST /system/volume` | `delta` ou `mute` |
| `REMOTE_MIC_MUTE` | `POST /system/mic` | `toggle=true` |
| `OPEN_URL` | — | Erro: local only |

Sem token → `ControlDeskError.Unauthorized`.

---

## 8. Persistência local

### 8.1 Hosts pareados (`JsonHostPreferences`)

| Plataforma | Arquivo | Diretório |
|------------|---------|-----------|
| Android | `control_desk_hosts.json` | `context.filesDir` |
| iOS | `control_desk_hosts.json` | Documents |

**Por host:** `id`, `name`, `host`, `port`, `osType`, `sortOrder`, **token**, `buttons[]`, `pinnedApps[]`.

No Android, o arquivo é substituído atomicamente e a última cópia válida fica em `control_desk_hosts.json.bak` para recuperação se uma gravação for interrompida. Reparear o mesmo IP/porta atualiza o token sem descartar botões ou apps fixos. Atualizar o APK pelo mesmo `applicationId` e assinatura conserva os dados privados; desinstalar o app ou instalar como outro pacote limpa/isolada essa persistência.

O identificador Android mudou de `com.controldesk.app` para `js.controldesk` em 01/09/2026. Uma instalação antiga com o identificador anterior tem um diretório privado separado e não transfere automaticamente seus pareamentos para o app novo. Mantenha `applicationId` estável nas versões publicadas.

**Ao parear:** se host novo, `DefaultButtonTemplates` cria VOL+ e MIC nos `buttons` (salvos mas **não exibidos** na grade dinâmica v1).

### 8.1.1 Perfis do deck (`DeckRepositoryImpl`)

Por computador: `deck_local_*.json` (perfis só do aparelho, perfil selecionado), `deck_alternated_*.json` (a vez das teclas que alternam) e `deck_shared_*.json` (cópia dos perfis do computador). Um arquivo ilegível é guardado com o sufixo `.invalid`.

### 8.2 Cache de ícones

`control_desk_icon_cache_v2.json` — mapa `buttonId → base64`; o cache anterior é descartado para remover imagens corrompidas. Quando chegam ícones novos, a grade conectada é atualizada pelo WebSocket e a imagem nova substitui uma entrada antiga no cache mobile.

`putIfAbsent` ao receber ícone novo; persistido em disco.

### 8.3 Android init

`ControlDeskApplication` → `PlatformStorage.init(context)` antes do Koin.

---

## 9. Rede e erros (`AgentGatewayImpl`)

| Situação | Mensagem / comportamento |
|----------|--------------------------|
| HTTP 401 | "Sessão expirada. Vá em + Parear, use o PIN do agente e pareie o PC de novo..." |
| Conexão recusada | "Agente offline. Abra o Control Desk no computador." |
| Outros | Mensagem da exceção ou genérica |

**Transporte:** HTTP cleartext (sem TLS v1).

---

## 10. Plataforma Android

**Manifest:**

- `INTERNET`
- `usesCleartextTraffic=true`
- `adjustResize` no teclado (formulário Pair)

**Default IP pareamento:** `10.0.2.2` (emulador).

---

## 11. Plataforma iOS

**ATS:** `NSAllowsArbitraryLoads=true` em `Info.plist`.

**Persistência:** Documents/`control_desk_hosts.json`.

Build: ver [ios-setup.md](ios-setup.md).

---

## 12. Tema e design (`DeskDesign`, `DeskColors`)

- Tema escuro estilo painel profissional
- Gradiente de fundo na Desk (`DeskColors.ScreenGradient`)
- Cores semânticas: `Accent` (azul), `Mint` (verde), `Danger` (vermelho), `Warning` (amarelo)
- `AppTheme` / `ControlDeskTheme` para Pair (Material3)

---

## 13. Testes

| Tipo | Local |
|------|-------|
| Domain | `ExecuteGridButtonUseCaseTest`, etc. |
| Android UI | `composeApp/src/androidInstrumentedTest/DeskScreenTest.kt` |
| Deck | `DeckTest`, `DeckRepositoryImplTest`, `DeckViewModelTest` |
| E2E | Não presente neste checkout |

**Contrato mínimo UI:** estado vazio com CTA; com host mockado exibe header + grade.

---

## 14. Roadmap mobile (não v1)

- [x] mDNS browse — listar PCs sem IP manual
- [ ] Pareamento QR
- [x] Páginas, pastas e perfis no deck
- [x] Editor de teclas no deck (mover é segurar e tocar no destino)
- [ ] Editor drag-and-drop de botões
- [ ] Exibir VOL+/MIC templates na grade ou mixer dedicado
- [x] Knobs rotativos de Volume e Mic na grade
- [ ] Revogar token no agente ao remover host
- [ ] HTTPS LAN opcional

---

## 15. Referência de código

| Área | Arquivo |
|------|---------|
| Navegação | `composeApp/.../App.kt` |
| Deck UI | `composeApp/.../ui/deck/` |
| Deck lógica | `composeApp/.../viewmodel/DeckViewModel.kt` |
| Temporizador e cronômetro | `composeApp/.../viewmodel/DeckTimers.kt`; alarme em `AndroidDeckAlarm.kt` e `IosDeckAlarm.kt` |
| Imagem da tecla | `composeApp/.../util/PicturePicker*.kt` |
| Deck modelo | `core/domain/.../model/Deck.kt` |
| OBS | `core/domain/.../model/Obs.kt`; `ObsFields` em `ui/deck/DeckKeyEditor.kt`; `keyStatus` em `ui/deck/DeckVisuals.kt` |
| Desk UI | `composeApp/.../DeskScreen.kt` |
| Pair UI | `composeApp/.../PairHostScreen.kt` |
| Desk lógica | `composeApp/.../viewmodel/DeskViewModel.kt` |
| Pair lógica | `composeApp/.../viewmodel/PairHostViewModel.kt` |
| Grade UI | `composeApp/.../components/WorkspacePanel.kt` |
| Mixer UI | `composeApp/.../components/MixerPanel.kt` (`VolumeAppTile`, `MicAppTile`) |
| Header | `composeApp/.../components/DeskHeader.kt` |
| DI | `composeApp/.../di/AppModule.kt` |
| Grid builder | `core/data/.../RunningAppsGridBuilder.kt` |
| Gateway HTTP | `core/data/.../AgentGatewayImpl.kt` |
| Pareamento remoto | `core/data/.../PairHostRemoteImpl.kt` |
