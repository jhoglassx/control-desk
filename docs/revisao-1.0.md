# Revisão para a versão 1.0

**Meta da 1.0:** o celular ou tablet funciona como um Stream Deck completo para Mac, Windows e Ubuntu.

Revisão de 29/12/2026, feita lendo o código do app e do agente e executando o que era seguro em um Mac. Atualizada depois que o deck entrou no código, e de novo com toque duplo, segurar, temporizador, digitar texto e sons, mais uma vez com teclas que alternam, imagem própria e perfis que acompanham o app, depois com o OBS e a ação aleatória, com o cronômetro, a gravação de macro e bloquear ou suspender, e por último com exportar, importar e copiar perfis, a grade de tamanho livre e o pedido HTTP. Os resultados do GitHub citados aqui são de etapas anteriores. Em 30/12/2026 ficou só o deck: a tela antiga de janelas, controles de dispositivos e grade foi removida do app e do agente.

## Resultado

O app é um Stream Deck no celular: o **deck**, uma grade de teclas em que o usuário coloca ações, com páginas, pastas e perfis, ações diferentes para tocar, tocar duas vezes e segurar, teclas que alternam a cada toque, sorteio de ação, temporizador, cronômetro, gravação de macro, bloquear e suspender o computador, controle do OBS Studio, pedidos HTTP, imagem própria, grade de tamanho livre, perfis que acompanham o app em uso e perfis que podem ser copiados, exportados e importados. Se o endereço do computador mudar, o app o procura na rede (teste no celular pendente). Os números dos testes automáticos estão em [feature-status.md](feature-status.md). O principal do deck foi usado em um celular Android de verdade, inclusive pela rede Wi‑Fi, mas nada rodou em um iPhone de verdade; digitar texto só rodou de verdade no Windows e no Ubuntu (X11), pelo GitHub, os sons só rodaram no Mac, o OBS só foi testado com um OBS simulado, bloquear e suspender nunca foram executados de verdade e o pedido HTTP nunca foi testado com um serviço de casa inteligente de verdade. Faltam executar um programa já escolhido no computador, as outras integrações, plugins e loja e imagem animada nas teclas.

## Comparação com o Stream Deck

✅ existe · 🟡 parcial · ❌ falta. “Existe” quer dizer código pronto; o que foi testado está na seção seguinte.

### Teclas e organização

| Função | Control Desk | O que falta |
|---|---|---|
| Grade de teclas | ✅ | |
| Tamanho da grade | ✅ | De 1 a 6 colunas e de 1 a 10 linhas, com o aparelho em pé, além dos tamanhos prontos |
| Título, ícone, cor e imagem por tecla | ✅ | Imagem do celular, recortada em quadrado |
| Imagem animada na tecla | ❌ | A imagem escolhida fica parada |
| Tecla com dois estados (ligado/desligado) | 🟡 | No deck, o mudo do volume e do microfone, o temporizador e o cronômetro (contando ou pausado), a tecla que alterna e as do OBS. Só o mudo e o estado do OBS são lidos do computador |
| Tecla com informação ao vivo | 🟡 | O mudo, o tempo do temporizador e do cronômetro e o estado do OBS (cena atual, gravando, pausado, ao vivo, mudo e câmera virtual) |
| Toque, toque duplo e segurar com ações diferentes | ✅ | |
| Páginas, deslizando | ✅ | |
| Pastas | ✅ | Pasta dentro de pasta também |
| Perfis | ✅ | Guardados no computador ou só no aparelho |
| Perfil que muda com o app em foco | ✅ | Precisa da conexão ao vivo com o computador. No Windows, o mais seguro é escolher o app em “Abertos agora” |
| Exportar, importar e copiar perfis | ✅ | Arquivo `.controldesk.json`, sem proteção. Arquivos não testados no iPhone |

### Ações

| Função | Control Desk | O que falta |
|---|---|---|
| Abrir app, projeto ou arquivo | 🟡 | A tecla abre apps; projetos e arquivos não podem ser escolhidos no app |
| Fechar app | ✅ | Encerra o app com todas as janelas |
| Abrir site | ✅ | |
| Enviar pedido HTTP | ✅ | Quem envia é o computador. Os redirecionamentos não são seguidos. Não testado com um serviço de verdade |
| Atalho de teclado | ✅ | |
| Tocar/pausar, próxima, anterior | ✅ | |
| Volume, mudo, microfone | ✅ | |
| Trocar saída e entrada de áudio | ✅ | Para alternar entre duas, use uma tecla que alterna, com uma saída em cada vez |
| Digitar um texto | ✅ | Até 2.000 caracteres; o texto é guardado sem proteção, não use para senhas. Alguns sistemas têm [limites](../desktop-agent/README.md#permissões) |
| Várias ações em sequência, com pausas | ✅ | Até 50 ações e 30 segundos de pausas por tecla |
| Alternar entre duas sequências | ✅ | Cada celular guarda em qual vez está; não lê o estado do computador |
| Ação aleatória | ✅ | **Sortear uma ação**: cada toque faz só uma das ações; a mesma pode sair duas vezes seguidas |
| Efeitos sonoros | ✅ | Arquivos mp3 e wav da pasta do usuário no computador; tocar de novo para, e há uma ação que para todos |
| Temporizador e cronômetro na tecla | ✅ | Contam no celular; um temporizador ou cronômetro por tecla |
| Gravar uma macro | ✅ | Grava o uso das teclas do deck. O teclado e o mouse do computador não são gravados, [por decisão](#decisão-o-que-a-macro-grava) |
| Bloquear a tela, suspender | ✅ | O celular não acorda o computador; nunca hiberna. No Windows, um app que impede a suspensão não é conferido. Nunca executado de verdade |
| Botões giratórios | ❌ | |

### Integrações

| Função | Control Desk | Observação |
|---|---|---|
| OBS (cena, gravação, transmissão, fontes) | ✅ | OBS 28 ou mais novo, no mesmo computador: cena, gravar, pausar, transmitir, silenciar áudio, mostrar ou esconder fonte, câmera virtual e salvar replay. Fontes dentro de grupos não são suportadas. Só testado com um OBS simulado |
| Casa inteligente e webhooks | 🟡 | Só por **Enviar pedido HTTP**, sem ler o estado do aparelho. Só testado com um servidor de teste local |
| Twitch, Spotify e outros serviços | ❌ | |
| Plugins e loja | ❌ | A loja e os plugins da Elgato são dela; não há como prometer os mesmos. Na 1.0: OBS e pedido HTTP (prontos no código) e executar um programa já escolhido no computador |

### Celular

| Função | Control Desk | O que falta |
|---|---|---|
| Android | ✅ | |
| iPhone e iPad | 🟡 | O código compila; falta o projeto Xcode e testar em aparelho |
| Vários computadores | ✅ | |
| Vários celulares no mesmo computador | ✅ | Usam os mesmos perfis do computador |
| Tela sempre ligada, modo painel | ✅ | Android |
| Vibrar ao tocar | 🟡 | No código do deck; não testado em aparelho |
| Papel de parede | ❌ | |

### O que já vai além

Funcionamento no Ubuntu e reencontro do computador quando o endereço muda.

## Revisão das funções atuais

| Função | Estado da verificação |
|---|---|
| Pareamento, PIN único, revogação | Testes automáticos e execução no Mac |
| Deck: teclas, páginas, pastas, perfis e gravação no computador | Testes automáticos e um teste real no emulador Android com um Mac: parear, criar, mover, abrir pasta e abrir app. Em um celular Android de verdade, parear e usar as teclas. Não testado no iPhone nem em Windows ou Ubuntu |
| Teclas que alternam | Testes automáticos e uso no emulador e em um celular Android de verdade |
| Perfil que acompanha o app | Testes automáticos e uso no emulador Android com um Mac: o perfil mudou ao abrir a Calculadora e voltou ao fechar. O mesmo funcionou em um celular Android de verdade. Não testado com Windows nem Ubuntu |
| Imagem própria na tecla | Testes automáticos e uso no emulador Android com um Mac, inclusive girando a tela ao escolher; em um celular Android de verdade, uma imagem de 36 megapixels veio em um perfil importado e apareceu sem fechar o app |
| OBS | Testes automáticos com um OBS simulado. Nunca testado com um OBS de verdade, em nenhum sistema |
| Ação aleatória | Testes automáticos |
| Exportar, importar e copiar perfis | Testes automáticos; no emulador e em um celular Android de verdade, um perfil foi exportado para arquivo e outro foi importado. Arquivos não testados no iPhone |
| Grade de tamanho livre | Testes automáticos e troca de tamanho vista no emulador e em um celular Android de verdade |
| Pedido HTTP | Testes automáticos; no emulador e em um celular Android de verdade, um pedido enviado pelo Mac chegou a um servidor de teste local. Nunca testado com um serviço de casa inteligente de verdade; no Windows e no Ubuntu, só conferido pelo compilador |
| Temporizador | Testes automáticos e uso no emulador e em um celular Android de verdade. Não testado no iPhone |
| Cronômetro | Testes automáticos e uso no emulador e em um celular Android de verdade. Não testado no iPhone |
| Gravar macro | Testes automáticos; no emulador Android, uma macro foi gravada e repetida com um OBS simulado; em um celular Android de verdade, com pedidos HTTP |
| Bloquear e suspender | Testes automáticos com computador simulado e tela vista no emulador Android. **Nunca executados de verdade, em nenhum sistema** |
| Toque duplo e segurar | Testes automáticos e uso no emulador e em um celular Android de verdade |
| Tocar sons | Testes automáticos e execução no Mac com MP3 e WAV. Não testado no Windows nem no Ubuntu |
| Digitar texto | Funcionou em janelas reais no Windows e no Ubuntu (X11), pelo GitHub, com acentos e emoji; no Mac foi testada apenas a recusa sem permissão |
| Aplicativos instalados | Execução no Mac: 102 apps instalados em 0,2 s, todos com ícone |
| Áudio: leitura e nível | Execução no Mac |
| Pastas do usuário; acesso fora delas é recusado | Execução no Mac |
| Listar e fechar janelas | No Windows e no Ubuntu, testes com janelas reais no GitHub, em etapa anterior; no Mac, só com computador simulado, porque o teste real depende da permissão |
| Atalhos de teclado e mídia | Recusa sem permissão testada; envio real não |
| Reencontrar o computador | Teste em um celular de verdade pendente |
| Windows | Testes no GitHub passaram, já com o deck das etapas anteriores, incluindo janelas reais; o instalador foi instalado, aberto e atualizado por cima lá |
| Ubuntu | Testes no GitHub com janelas reais passaram no X11, já com o deck das etapas anteriores; o instalador foi instalado e aberto lá. No GNOME com Wayland o teste de janelas passou uma vez e falhou outra, ao focar uma janela; com a correção, passou |
| macOS no GitHub | Testes automáticos passaram |
| iPhone e iPad | O app compila e os testes automáticos dele passam no simulador; as telas não foram abertas |
| Instaladores e atualização | [Guia](instalar.md); o do Mac foi gerado; os do Windows e do Ubuntu foram instalados e abertos no GitHub, já com o deck das etapas anteriores |

### Defeitos corrigidos

1. **Control + setas e outras teclas de navegação** no Mac iam sem a marca que o sistema espera, e podiam ser ignoradas.
2. **Conexão esquecida aberta:** ao trocar de computador ou desconectar, o celular deixava a conexão antiga ativa e o agente continuava atendendo. Há teste novo, que falha sem a correção.
3. **Motivo escondido:** o celular mostrava “Erro do agente (500)” em vez do motivo.
4. **Sistema errado:** computadores achados na rede eram salvos sempre como Mac. Agora o agente informa o sistema.
5. Textos do app que diziam “Mac” para qualquer computador, e uma mensagem do Mac que aparecia em inglês.

### Pendências conhecidas

| Pendência | Efeito |
|---|---|
| Comunicação sem criptografia na rede local | Em Wi‑Fi público, alguém pode capturar o acesso, os textos das teclas de digitar texto e as chaves dos pedidos HTTP guardados nos perfis |
| Token do celular sem proteção do sistema | Quem acessar os dados do app pode usá-lo |
| Alguns símbolos em atalhos no Windows | Em teclados onde o símbolo exige Shift, a tecla sai errada |
| Texto das teclas sem proteção | Quem acessar o computador ou o celular pode lê-lo; não serve para senhas |
| Chaves dos pedidos HTTP sem proteção | Ficam no computador, nos celulares que usam o perfil e no arquivo exportado |
| Redirecionamento em pedido HTTP | A tecla mostra erro, mesmo que o serviço já tenha agido |
| OBS | Precisa estar aberto; modo portátil no Windows e porta ou senha passadas por linha de comando não são detectados; em **gravar** e **transmitir**, uma falha depois que o OBS aceita o pedido só aparece no estado da tecla |
| Suspender | O celular não acorda o computador. O Windows não confere se um app está impedindo a suspensão. Se a suspensão falhar depois da resposta ao celular, só o log do agente registra |
| Teclas que alternam | Se o estado mudar por fora, ou por outro celular, a tecla pode mostrar a vez errada |
| Alarme do temporizador | Só é garantido com o app aberto; no iPhone, a chave de silencioso pode calar o som |
| Pastas com mais de 200 itens | A lista é cortada sem aviso |
| Certificados da Apple e do Windows | Avisos de segurança na instalação |
| App sem CI | Os testes do app só rodam manualmente |
| Agente antigo, sem o deck | Perfis só no aparelho, e as teclas que agem no computador não funcionam até atualizar |
| Agente antigo, sem o OBS | As teclas do OBS pedem para atualizar o Control Desk no computador |
| Agente antigo, sem `/identify` | Se o endereço do computador mudar, é preciso parear de novo |
| Agente antigo, sem o pedido HTTP | As teclas com pedido HTTP pedem para atualizar o Control Desk no computador |

## Plano da 1.0

Cada etapa termina utilizável e só fecha depois de testada nos três sistemas.

1. **Provar a base.** Rodar os testes reais em Windows e Ubuntu pelo GitHub e testar janelas e atalhos no Mac com a permissão dada.
   **Em andamento:** Windows e Ubuntu passaram; falta testar no Mac com a permissão.
2. **O deck.** Teclas livres com título, ícone e cor; tamanho da grade; páginas, pastas e perfis; editor no celular; vibração. Usa as ações que já existem, incluindo atalhos e mídia. Imagem própria na tecla.
   **Pronto no código, falta testar** no celular e nos três sistemas.
3. **Ações.** Digitar texto, sequência com pausas, alternar, aleatória, toque duplo e segurar, sons, temporizador, cronômetro, gravar macro, bloquear e suspender, alternar saída de áudio.
   **Pronto no código, falta testar** no celular e nos três sistemas. Para alternar entre duas saídas de áudio, usa-se a tecla que alterna.
4. **Automático e integrações.** Perfil pelo app em foco, estados e informação ao vivo, botões giratórios para qualquer ação, OBS, pedido HTTP, exportar e importar.
   **Em andamento:** prontos no código o perfil pelo app em foco, que falta testar no iPhone e com Windows ou Ubuntu, o OBS com estado ao vivo, que falta testar com um OBS de verdade, o pedido HTTP, que falta testar com um serviço de verdade e no Windows e Ubuntu, e exportar e importar, que falta testar no iPhone. Faltam informação ao vivo para outras ações e botões giratórios para qualquer ação.
5. **Lançamento.** Criptografia, projeto do iPhone, papel de parede e ícone animado, certificados, publicação.
   **Não começada.**

### Decisão: onde ficam os perfis

Quem usa escolhe, perfil por perfil:

- **No computador**, guardado pelo agente. Todos os aparelhos usam o mesmo perfil, a mudança chega na hora e trocar de aparelho não perde nada. Com o computador desligado, o celular mostra a última cópia.
- **Só neste aparelho.** Os outros não veem o perfil.

Dá para mover um perfil de um lugar para o outro. Em qualquer caso, as sequências rodam no computador, sem depender do Wi‑Fi no meio.

### Decisão: o que a macro grava

A macro grava o uso das **teclas do deck**, e não o teclado nem o mouse do computador. O Ubuntu com Wayland não permite isso, e gravar significaria observar tudo o que se digita. A decisão vale igual para Mac, Windows e Ubuntu.

## Fontes

Funções confirmadas nas páginas da Elgato: [o que é](https://www.elgato.com/us/en/explorer/products/stream-deck/what-is-a-stream-deck/), [aplicativo](https://www.elgato.com/us/en/s/stream-deck-app), [celular](https://www.elgato.com/us/en/s/stream-deck-mobile), [várias ações](https://www.elgato.com/us/en/explorer/products/stream-deck/how-to-use-multi-actions/), [pastas](https://www.elgato.com/us/en/explorer/products/stream-deck/how-to-use-folders-stream-deck/), [perfis automáticos](https://www.elgato.com/us/en/explorer/products/stream-deck/smart-profiles-stream-deck/), [perfis](https://docs.elgato.com/stream-deck/profiles/getting-started/).

Não confirmadas nessas páginas, incluídas por conhecimento geral do produto: toque duplo e segurar, alternar entre duas sequências, dois estados por tecla, bloquear e suspender, exportar e importar, vibração. A central de ajuda da Elgato recusou a leitura.
