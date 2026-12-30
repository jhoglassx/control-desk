# App do celular (Android e iOS)

O celular é um deck de teclas que age no computador pela rede local. Regras das teclas e API do agente: [spec.md](spec.md). Módulos: [architecture.md](architecture.md).

Kotlin Multiplatform, Compose Multiplatform, MVI (ViewModel com `StateFlow`), Koin e Ktor.

## Telas

`App.kt` tem duas telas (`Deck` e `Pair`) e a tela inicial sem computador.

| Tela | Quando aparece |
|---|---|
| **Conectar computador** (`ConnectComputer`) | Não há computador pareado. O botão **Conectar computador** abre o pareamento |
| **Deck** (`DeckScreen`) | Há computador pareado |
| **Pareamento e configurações** (`PairHostScreen`) | Botão **Configurações** do deck ou o botão da tela inicial |

No Android o app funciona em modo painel: tela sempre ligada, pode ser o app inicial e, depois do primeiro pareamento, **Configurações** pede o PIN administrativo (inicial `8741`). Esse PIN não é o do computador e não faz parte do protocolo.

## Deck

| Elemento | Comportamento |
|---|---|
| Topo | Nome do perfil (trocar, configurar, criar, importar e, com vários computadores, trocar de computador), **Editar deck** e **Configurações**. Dentro de pasta, seta para sair |
| Grade | Páginas deslizáveis; deitado, gira quando isso deixa as teclas maiores |
| Gestos | Tocar, tocar duas vezes e segurar. A tecla mostra que está executando e vibra; o erro aparece em aviso |
| Editar | Tocar abre o editor; segurar pega a tecla e o próximo toque escolhe a nova posição. Adiciona e remove páginas |
| Editor | Título, emoji ou imagem, cor, ações por gesto, **Alternar a cada toque**, **Sortear uma ação** e remover a tecla |
| Gravar macro | Uma barra mostra quantas ações foram gravadas, com **Cancelar** e **Concluir** |
| Temporizador | Ao terminar, o aviso **Tempo esgotado** aparece em qualquer tela |
| Deck vazio | **Criar deck** ou **Importar perfil** |

O editor busca no computador os aplicativos instalados, os dispositivos de áudio, os arquivos de som e as cenas do OBS. O estado de mudo, o OBS, as mudanças nos perfis e o aplicativo em uso chegam pelo WebSocket.

## Conexão

`ConnectionViewModel` mantém o WebSocket com o computador selecionado.

- Sem resposta por 4 s, o deck mostra “Sem conexão com \<nome>. Procurando na rede…”.
- Cada busca dura 8 s. A espera entre buscas dobra até 1 minuto, porque procurar acorda a rede.
- O computador encontrado em outro endereço é reconhecido por `POST /identify`, sem enviar o token ([detalhes](spec.md#reconhecer-o-computador)). O app salva o endereço novo e reconecta; os decks são mantidos.
- Exige o agente 2.x com `/identify`. Com um agente anterior, é preciso parear de novo quando o endereço muda.

## Pareamento

**Buscar computador na mesma rede** procura por 8 s (NSD no Android, Bonjour no iOS); escolher um resultado preenche nome, endereço e porta. O preenchimento manual continua disponível. Falta digitar o PIN de 6 dígitos mostrado pelo agente.

Depois de parear, o computador pareado passa a ser o selecionado. Parear de novo o mesmo computador, mesmo em outro endereço, atualiza a entrada e mantém os decks. **Remover** apaga o computador só do celular; o token é revogado na página do agente.

## Persistência

Android usa `filesDir`; iOS usa Documents.

| Arquivo | Conteúdo |
|---|---|
| `control_desk_hosts.json` | Computadores e tokens, sem criptografia. A última cópia válida fica em `.bak` |
| `deck_local_*.json` | Perfis só do aparelho e perfil escolhido |
| `deck_alternated_*.json` | A vez das teclas que alternam |
| `deck_shared_*.json` | Cópia dos perfis do computador |

Um arquivo de perfis ilegível é guardado com o sufixo `.invalid`. Desinstalar o app apaga esses dados.

## Erros

| Situação | Mensagem |
|---|---|
| `401` | “Este aparelho não está mais conectado a este computador. Em Configurações, conecte de novo com o PIN.” |
| Sem resposta | “Agente offline. Abra o Control Desk no computador.” |
| Recusa do agente | O motivo enviado por ele |

## Plataformas

- **Android:** SDK mínimo 26. Permissões `INTERNET`, `VIBRATE` e `CHANGE_WIFI_MULTICAST_STATE`; HTTP sem TLS liberado.
- **iOS:** há código e `Info.plist`, mas falta o projeto Xcode. Ver [ios-setup.md](ios-setup.md).

## Código

| Área | Arquivo |
|---|---|
| Navegação | `composeApp/.../App.kt` |
| Deck | `composeApp/.../ui/deck/` e `viewmodel/DeckViewModel.kt` |
| Temporizador e cronômetro | `composeApp/.../viewmodel/DeckTimers.kt` |
| Conexão e busca | `composeApp/.../viewmodel/ConnectionViewModel.kt`; `core/domain/.../usecase/FindHostUseCase.kt` |
| Pareamento | `composeApp/.../ui/pair/`, `viewmodel/PairHostViewModel.kt`; `core/domain/.../usecase/PairHostUseCase.kt` |
| Modelo do deck | `core/domain/.../model/Deck.kt`, `DeckHttp.kt`, `DeckTransfer.kt`, `Obs.kt` |
| Rede | `core/protocol/.../AgentApiClient.kt`; `core/data/.../` |
