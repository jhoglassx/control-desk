# Control Desk — Especificação

O celular (Android ou iOS) é um deck de teclas, no estilo Stream Deck, que age no computador (macOS, Windows ou Linux/Ubuntu) por um agente na rede local. Não há nuvem nem relay. O app está descrito em [mobile-app.md](mobile-app.md) e os módulos em [architecture.md](architecture.md).

## 1. Agente

Uso, permissões, variáveis e pacotes estão no [README do agente](../desktop-agent/README.md).

1. As funções existem nos três sistemas; diferenças só quando o sistema não permite.
2. Porta `8741` por padrão, anunciada em `_controldesk._tcp`. Falha no mDNS não impede o agente de rodar.
3. A configuração é uma página local com PIN, endereços, permissões, aparelhos conectados, atualização e início automático.
4. Dados em `~/.control-desk/`: `paired.json` (só o hash de cada token), `deck.json` (perfis; se estiver ilegível, é preservado como `deck.invalid.json`) e `agent-native.log`. Títulos de janelas, caminhos, PIN e tokens não vão para o log.

## 2. Pareamento e segurança

| Regra | Detalhe |
|---|---|
| PIN | 6 dígitos, vale 10 minutos e um único aparelho |
| Tentativas | 5 inválidas por endereço e 30 no total em 5 minutos (`429`) |
| Token | Um por aparelho, revogável na página local; a revogação desconecta a sessão |
| Fluxo | `GET /health`, depois `POST /pair` com `{"pin":"..."}`; o app salva o computador e o token |
| Mesmo computador | Reconhecido por `/identify` (ou pelo mesmo endereço e porta): a entrada é atualizada, não duplicada, e os decks são mantidos |
| Seleção | O computador recém-pareado passa a ser o selecionado |
| Remover no celular | Apaga só os dados locais; não revoga o token |

### Reconhecer o computador

Se o computador selecionado fica cerca de 4 s sem conexão, o app o procura na rede (buscas de 8 s, com pausas crescentes até 1 minuto) e, antes de usar um endereço novo, confere quem responde:

1. O app envia a `POST /identify` um `nonce` hexadecimal aleatório (32 a 128 caracteres).
2. O agente responde `{"proofs":[...]}`, uma prova por aparelho pareado: HMAC-SHA256 do `nonce`, com o hash SHA-256 (em hexadecimal) do token como chave.
3. O app calcula a prova do seu token. Se estiver na lista, salva o endereço novo e reconecta.

O token não é enviado a uma máquina não verificada durante a busca. Sem TLS, isso não protege contra alguém na rede que repasse o desafio ao computador verdadeiro.

### Segurança atual

- HTTP e WebSocket sem TLS; o agente escuta em `0.0.0.0`.
- `/setup*` e `/` atendem só o próprio computador, com verificação de `Host` e `Origin`.
- Textos e chaves de pedidos HTTP ficam sem proteção nos perfis; `GET /deck` os entrega a todos os aparelhos pareados e o arquivo exportado os inclui.
- O celular guarda o token sem criptografia.

## 3. API do agente

| Método | Rota | Auth | Comportamento |
|---|---|---|---|
| GET | `/health` | Não | `ok`, `version`, `os`, `features`, `accessibilityEnabled` (quando o sistema tem essa permissão) |
| POST | `/pair` | Não | PIN → `token` |
| POST | `/identify` | Não | `nonce` → `proofs` |
| WS | `/ws?token=…` | Token | Avisos do agente para o celular |
| GET | `/apps/installed` | Bearer | Aplicativos instalados, com ícone |
| GET | `/devices` | Bearer | Dispositivos de áudio: `{devices, diagnostics}` |
| POST | `/files/browse` | Bearer | Pastas do usuário; `extensions` filtra os arquivos |
| GET | `/deck` | Bearer | Perfis do computador: `{revision, profiles}` |
| PUT | `/deck` | Bearer | Substitui os perfis; `409` se a `revision` mudou; até 16 MiB |
| POST | `/deck/run` | Bearer | Executa em ordem as ações de uma tecla |
| GET | `/obs` | Bearer | Cenas, fontes, áudios e estado do OBS, ou o motivo da falha |
| GET/POST | `/setup*` | Local | Página de configuração |

Rota protegida sem token válido responde `401`. DTOs em `core/protocol/.../AgentDtos.kt`; o cliente é `AgentApiClient.kt`.

`features` anuncia `apps`, `files`, `audio`, `devices`, `deck`, `text`, `sounds`, `obs`, `system`, `http` e `identify`. `DeckRunRequest` é `actions[]` com `type`, `value` e `extra`.

### WebSocket

O agente envia `apps` (aplicativos abertos, para o perfil que acompanha o app), `audio` (mudo), `obs` (estado; vazio quando o OBS fecha), `deck` (`deckRevision`: os perfis mudaram), `alive` (a cada 10 s) e `error`. O celular só escuta; fica conectado depois da primeira mensagem aceita, dá a conexão por perdida após 25 s de silêncio e tenta de novo a cada 500 ms.

### Áudio

Níveis de 0 a 100. Ajustar o nível tira o mudo. Sem mudo nativo, usa o nível 0. Trocar o dispositivo padrão só dá certo quando o agente confirma a troca; um dispositivo ausente gera erro e nenhum outro é escolhido.

## 4. Deck

| Regra | Detalhe |
|-------|---------|
| Tamanho | De 1 a 6 colunas e de 1 a 10 linhas com o aparelho em pé, além dos tamanhos prontos (6, 8, 15, 24 e 32 teclas). As teclas mantêm a ordem; deitado, a grade gira quando isso deixa as teclas maiores. Teclas que não cabem ficam guardadas e voltam quando a grade aumenta |
| Organização | Perfis com páginas e pastas (uma pasta pode ter outras). A última página principal não pode ser removida |
| Tecla | Título, cor, emoji ou ícone do app e ações em ordem, separadas para tocar, tocar duas vezes e segurar. Só teclas com toque duplo esperam o segundo toque |
| Alternar | Opcional no toque: a segunda vez tem ações, título, emoji ou imagem e cor próprios, e as duas vezes precisam de ação. A tecla só troca de vez se o toque funcionou. Toque duplo e segurar não mudam. Cada celular guarda a vez de cada tecla, sem ler o estado do computador |
| Ação aleatória | Opcional por gesto com duas ou mais ações (**Sortear uma ação**): cada toque faz só uma, sorteada; pausas não entram no sorteio e a mesma pode sair duas vezes seguidas |
| Imagem própria | Escolhida no seletor de fotos do sistema, sem acesso às outras; recortada em quadrado de 192 px, sem animação, guardada no perfil |
| Perfil que acompanha o app | Um perfil pode ser ligado a aplicativos (pelo caminho ou, sem igual, pelo nome). Aparece quando um deles está em uso; em outros, volta o último perfil escolhido pelo usuário. Não muda durante a edição ou com uma caixa de configuração aberta, nem quando nenhuma janela de app está em uso. Precisa da conexão WebSocket |
| Ações no computador | `open`, `close`, `website`, `http`, `keys`, `text`, `sound`, `stop_sounds`, `volume`, `mic`, `output`, `input`, `obs`, `system`, `delay` |
| Ações no celular | `folder`, `next_page`, `previous_page`, `profile`, `timer`, `stopwatch`; rodam depois das do computador, e só se elas derem certo |
| Limites | Por gesto: até 50 ações e 30 segundos de pausas somadas |
| Temporizador | De 1 segundo a 24 horas; um temporizador ou cronômetro por tecla. Roda no celular: tocar inicia ou pausa; segurar zera, se a tecla não tiver ações de segurar. Continua ao trocar de página, perfil ou computador; remover ou mudar o tempo zera. Ao terminar, aviso em qualquer tela e alarme de até 1 minuto, garantido só com o app aberto (no iPhone, a chave de silencioso pode calar o som) |
| Cronômetro | `stopwatch`: conta no celular; tocar inicia ou pausa, segurar zera, se a tecla não tiver ações de segurar. Continua ao trocar de página, perfil ou computador; remover a ação zera |
| Gravar macro | Na escolha da ação, **Gravar macro: usar as teclas do deck**. As teclas usadas executam de verdade; **Concluir** acrescenta à tecla editada o que o computador executou com sucesso, com as pausas entre os toques (até 5 s cada), dentro dos limites por gesto. Pastas, páginas, perfis, temporizador e cronômetro funcionam, mas não são gravados. O teclado e o mouse do computador não são gravados, por decisão: o Ubuntu com Wayland não permite e isso exigiria observar tudo o que se digita |
| Bloquear ou suspender | `system` com `lock` ou `sleep`. `sleep` é a última ação no computador; o celular recebe a resposta e o computador suspende 1 s depois; repetição em menos de 10 s é ignorada; nunca hiberna. Nada é perguntado ao usuário. Recusado com mensagem se o computador não oferece ou o administrador não permite suspender e, no macOS e no Ubuntu, se um app está impedindo. No Windows com Modern Standby, apaga a tela, o que inicia o modo de espera. O celular não acorda o computador |
| Texto | `text`: até 2.000 caracteres, na janela em foco; nova linha é Enter. Guardado sem proteção: não serve para senhas. Limites por sistema no [README do agente](../desktop-agent/README.md#permissões) |
| Som | `sound`: mp3 ou wav dentro da pasta do usuário no computador; o mesmo arquivo de novo para; até 8 ao mesmo tempo. `stop_sounds` para todos |
| OBS | `obs`: trocar de cena, gravar, pausar a gravação, transmitir, silenciar um áudio, mostrar ou esconder uma fonte da cena no ar, câmera virtual e salvar replay (o buffer de replay precisa estar iniciado no OBS). Exige OBS 28 ou mais novo, aberto, com o servidor WebSocket ativado. O agente lê porta e senha da configuração do próprio OBS, sem alterá-la, e conecta só ao mesmo computador; a senha não vai para o celular nem para o log. As teclas mostram o estado ao vivo, que depende da conexão WebSocket. Fontes dentro de grupos, modo portátil no Windows e porta ou senha por linha de comando não são suportados. Gravar e transmitir dão certo quando o OBS aceita o pedido; uma falha posterior só aparece no estado da tecla |
| Pedido HTTP | `http`: **Enviar pedido HTTP**; o computador envia, com o endereço (`http` ou `https`, até 2.000 caracteres) em `value` e, em `extra`, um JSON com `method` (GET, POST, PUT, PATCH ou DELETE), `headers` (até 20 linhas `Nome: valor`) e `body` (até 16 KB). O tipo do conteúdo é automático se não houver cabeçalho. Limite de 10 s; só resposta 2xx é sucesso. Redirecionamentos não são seguidos e viram erro, mesmo que o serviço já tenha agido. Usa o curl do sistema, com os dados pela entrada padrão: nada secreto na linha de comando, no log ou nas mensagens de erro. Endereço, cabeçalhos e conteúdo ficam no perfil sem proteção |
| Duplicar perfil | Em **Configurar este perfil**. A cópia fica no mesmo lugar do original |
| Exportar perfil | Em **Configurar este perfil**, com aviso antes. Arquivo `<nome>.controldesk.json`, formato `control-desk-profile` versão 1, até 16 MB, com tudo do perfil (textos, endereços, imagens e chaves de pedidos HTTP), sem proteção |
| Importar perfil | No menu de perfis e no deck vazio. Pede confirmação e onde guardar. Recusa arquivo de outro formato, de versão mais nova, danificado ou grande demais |
| Cópia e importação | Viram um perfil novo e independente, inclusive temporizadores e cronômetros. Aplicativos ligados só vão junto se nenhum outro perfil os usar; nome repetido ganha número (a cópia, “(cópia)”). Ações que trocam para outro perfil, abrem apps ou tocam sons continuam apontando para o que apontavam e podem precisar de ajuste em outro computador |
| Validação | O agente confere todas as ações antes de começar; uma inválida não deixa a tecla pela metade. Na execução, para na primeira falha |
| Fechar app | Encerra o app com todas as janelas; Finder e Explorer são preservados |
| Onde fica | No computador ou só no aparelho; dá para mover. O perfil só sai do lugar antigo depois de salvo no novo |
| Conflito | Quem salva sobre uma versão antiga recebe `409`, vê a versão do computador e tenta de novo |
| Sem conexão | Mostra a cópia guardada dos perfis do computador; mudanças neles não são salvas |
| Agente sem `/deck` | Perfis só no aparelho; as ações no computador não funcionam até atualizar o agente |

## 5. Fora de escopo

- Relay, nuvem ou VPN integrada.
- Acordar o computador, mouse remoto e transmitir a tela para o celular.
- Loja de plugins.
- TLS na rede local (planejado no [roadmap](roadmap.md)).
