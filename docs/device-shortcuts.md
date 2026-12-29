# Dispositivos e ações pelo agente

## Fluxo implementado

1. Na tela principal, toque em **+ / Adicionar atalho** → **Adicionar controle ou dispositivo**.
2. Escolha câmera, microfone, saída de áudio ou outro dispositivo.
3. Escolha **Dispositivo detectado pelo agente** e aguarde a descoberta.
4. Selecione o dispositivo. O padrão recomendado é **Abrir todos os controles**: o card abre uma tela dedicada de controles Material 3. Alternativamente, escolha uma ação direta suportada. Mesmo sem ações, é possível salvar o painel para consultar disponibilidade e permissões.
5. Defina o nome e salve. Reordenação e tamanhos 1×1, 2×1, 2×2 e 1×2 continuam disponíveis.

O caminho completo é **mobile → API autenticada do agente → adaptador nativo → dispositivo**. Não há acesso direto do celular ao periférico e não é necessário integrar cada aplicativo para os controles nativos suportados.

As alternativas **Abrir aplicativo** e **Abrir painel web** permanecem disponíveis, mas não representam controle direto de hardware. Os knobs antigos continuam controlando o áudio padrão do computador; um atalho associado a dispositivo físico executa a ação escolhida, sem confundir o dispositivo com o áudio padrão.

## Suporte entregue

| Sistema / categoria | Origem | Ações |
|---|---|---|
| macOS / câmeras | AVFoundation, por UID | Modos de foco, exposição e balanço de branco que o driver oferecer, após autorização. O sistema não permite ligar/desligar |
| macOS / áudio | CoreAudio, por UID | Selecionar padrão; mute e nível quando disponíveis |
| Windows / câmeras | PnP e DirectShow | Ligar/desligar com confirmação do Windows no computador; modos que o driver oferecer |
| Windows / áudio | Core Audio | Selecionar padrão, mute e nível |
| Linux / câmeras | V4L2 e `v4l2-ctl` | Privacidade e modos que o driver oferecer |
| Linux / áudio | `pactl` (PulseAudio ou PipeWire) | Selecionar padrão, mute e nível |

O estado dos testes por sistema está no [README do agente](../desktop-agent/README.md#funções-por-sistema).

Não existe suporte automático a todo periférico USB/Bluetooth ou a todo parâmetro de câmera. O catálogo cobre as categorias acima. Zoom e valores manuais contínuos de foco/exposição, protocolos de câmeras IP, plugins de fabricantes e captura em OBS/Teams/Zoom continuam fora desta entrega. Os modos nativos de foco/exposição/balanço de branco no Mac dependem das capacidades e permissões de cada câmera.

No Windows, desabilitar o dispositivo afeta o sistema e alguns drivers exigem reinício. O agente não solicita elevação silenciosa. No Linux, privacidade não significa remover/desligar eletricamente o dispositivo. No macOS, não se apresenta uma câmera detectada como “ligada” ou “capturando”: disponibilidade não é captura.

## Identidade, execução e confirmação

- O atalho guarda seu próprio ID, o ID nativo do dispositivo e a operação. Nome, posição e tamanho não dependem do estado do hardware.
- IDs: UID de câmera e CoreAudio no Mac; InstanceId PnP no Windows; alias `/dev/v4l/by-id` ou caminho de hardware + índice de interface no Linux; nome persistente do servidor de áudio para PulseAudio/PipeWire. O fallback de câmera Linux pode mudar se a porta/caminho de hardware mudar.
- Nomes iguais não identificam dispositivos. O agente reconsulta o catálogo a cada comando, valida capacidade/parâmetros e nunca usa outro dispositivo como fallback.
- Alternar mute/disponibilidade consulta um estado recente e envia um comando explícito com o estado desejado. O mobile bloqueia toques concorrentes para o mesmo dispositivo durante a execução.
- Depois do comando, o agente consulta o estado até cinco vezes e só retorna `confirmed=true` se confirmar a alteração. Falha, remoção ou resultado não confirmado não geram sucesso fictício e não causam reenvio automático.
- O painel consulta o catálogo a cada cinco segundos quando o computador selecionado possui atalhos nativos, além da atualização após uma ação. Respostas antigas são descartadas por geração de requisição.
- Um dispositivo desconectado conserva o card e seu layout, com indicação de indisponibilidade. Estado desconhecido não é apresentado como ativo. O estado de dispositivos fica separado do foco e das janelas de aplicativos.

## Contrato implementado

Ambas as rotas exigem Bearer token de pareamento:

- `GET /devices` → `DeviceCatalogResponse { devices, diagnostics }`.
- `POST /devices/actions` → `DeviceActionRequest { deviceId, action, booleanValue?, level? }`.
- Resposta de comando → `DeviceActionResponse { device, confirmed }` com o estado confirmado.

`DeviceInfo` informa `id`, `name`, `kind`, `adapter`, `capabilities`, estados opcionais (`enabled`, `muted`, `level`, `isDefault`) e `notice`. `diagnostics` distingue adaptadores indisponíveis de uma lista simplesmente vazia; a falha de um adaptador não esconde dispositivos de outros.

Ações de transporte: `SET_ENABLED`, `SET_MUTED`, `SET_LEVEL` (0–100), `SET_DEFAULT`. Operações do atalho incluem habilitar, desabilitar, alternar disponibilidade, mutar, desmutar, alternar mute, nível fixo e dispositivo padrão. Parâmetros são tipados; o mobile não envia comandos de shell nem scripts arbitrários.

`ControlShortcut` preserva compatibilidade com os atalhos antigos de app/URL. `ShortcutDestination.DEVICE` e `ActionType.REMOTE_DEVICE` usam `ExecuteDeviceShortcutUseCase` → `AgentGateway` → `AgentApiClient`. O editor mantém estado/intents MVI. No agente, `agent.rs` valida e confirma ações e `platform` encapsula cada integração nativa.

## Permissões

- **macOS:** o painel solicita a autorização de câmera; confirme o diálogo no computador. Se já negada, autorize em Ajustes → Privacidade e Segurança → Câmera.
- **Windows:** ligar/desligar câmera abre a confirmação do Windows no computador.
- **Linux:** requer `v4l-utils` para câmeras e `pactl` para áudio. Grupos e driver continuam aplicáveis.

Nenhuma permissão é elevada silenciosamente. `GET /setup/devices` mostra o mesmo diagnóstico antes de parear e só atende o próprio computador.

## Painel de controles

O atalho **Abrir todos os controles** guarda `OPEN_CONTROLS`; abrir o painel não envia ação ao dispositivo. Controles ausentes têm explicação; desconectar não remove o card nem altera tamanho ou posição.

`settings` traz `authorization`, `focusMode`, `exposureMode` e `whiteBalanceMode`. Ações: `FOCUS_*`, `EXPOSURE_*` e `WHITE_BALANCE_*` com `LOCKED`, `AUTO` ou `CONTINUOUS`, e `REQUEST_CAMERA_ACCESS`, que aguarda até 95 segundos pelo diálogo.
