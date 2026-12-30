# Revisão para a versão 1.0

**Meta da 1.0:** o celular ou tablet funciona como um Stream Deck completo para Mac, Windows e Ubuntu.

Revisão de 29/12/2026, feita lendo o código do app e do agente e executando o que era seguro em um Mac. Atualizada depois que o deck entrou no código, e de novo com toque duplo, segurar, temporizador, digitar texto e sons, mais uma vez com teclas que alternam, imagem própria e perfis que acompanham o app, depois com o OBS e a ação aleatória, e por último com o cronômetro, a gravação de macro e bloquear ou suspender. Os testes de Windows e Ubuntu no GitHub rodaram ainda sem o deck e sem essas funções.

## Resultado

Além do **controle de aplicativos, janelas, áudio e câmeras**, o código agora tem a base de um Stream Deck: o **deck**, uma grade de teclas em que o usuário coloca ações, com páginas, pastas e perfis, ações diferentes para tocar, tocar duas vezes e segurar, teclas que alternam a cada toque, sorteio de ação, cronômetro, gravação de macro, bloquear e suspender o computador, controle do OBS Studio, imagem própria e perfis que acompanham o app em uso. Os 159 testes do app passam, e no Mac passam os testes do agente (24 de unidade e 17 de integração); o código dele para Windows e Linux só foi conferido pelo compilador. Nada disso foi testado em um celular de verdade, digitar texto ainda não rodou de verdade em nenhum sistema, os sons só rodaram no Mac, o OBS só foi testado com um OBS simulado, nunca com o verdadeiro, e bloquear e suspender nunca foram executados de verdade em nenhum sistema. Faltam as outras integrações, plugins e loja e imagem animada nas teclas.

## Comparação com o Stream Deck

✅ existe · 🟡 parcial · ❌ falta. “Existe” quer dizer código pronto; o que foi testado está na seção seguinte.

### Teclas e organização

| Função | Control Desk | O que falta |
|---|---|---|
| Grade de teclas | ✅ | |
| Tamanho da grade | 🟡 | 6, 8, 15, 24 ou 32 teclas por página; falta escolher linhas e colunas livremente |
| Título, ícone, cor e imagem por tecla | ✅ | Imagem do celular, recortada em quadrado |
| Imagem animada na tecla | ❌ | A imagem escolhida fica parada |
| Tecla com dois estados (ligado/desligado) | 🟡 | No deck, o mudo do volume e do microfone, o temporizador e o cronômetro (contando ou pausado), a tecla que alterna e as do OBS. Só o mudo e o estado do OBS são lidos do computador |
| Tecla com informação ao vivo | 🟡 | Volume e estado de dispositivos, na tela de apps; no deck, o mudo, o tempo do temporizador e do cronômetro e o estado do OBS (cena atual, gravando, pausado, ao vivo, mudo e câmera virtual) |
| Toque, toque duplo e segurar com ações diferentes | ✅ | |
| Páginas, deslizando | ✅ | |
| Pastas | ✅ | Pasta dentro de pasta também |
| Perfis | ✅ | Guardados no computador ou só no aparelho |
| Perfil que muda com o app em foco | ✅ | Precisa da conexão ao vivo com o computador. No Windows, o mais seguro é escolher o app em “Abertos agora” |
| Exportar, importar e copiar perfis | ❌ | Só dá para mover um perfil entre o computador e o aparelho |

### Ações

| Função | Control Desk | O que falta |
|---|---|---|
| Abrir app, projeto ou arquivo | 🟡 | A tecla do deck abre apps; projetos e arquivos, só pela tela de apps |
| Fechar app ou janela | ✅ | |
| Abrir site | ✅ | |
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
| Botões giratórios | 🟡 | Volume e microfone, na tela de apps; o deck não tem |

### Integrações

| Função | Control Desk | Observação |
|---|---|---|
| OBS (cena, gravação, transmissão, fontes) | ✅ | OBS 28 ou mais novo, no mesmo computador: cena, gravar, pausar, transmitir, silenciar áudio, mostrar ou esconder fonte, câmera virtual e salvar replay. Fontes dentro de grupos não são suportadas. Só testado com um OBS simulado |
| Twitch, Spotify, casa inteligente e outros serviços | ❌ | |
| Plugins e loja | ❌ | A loja e os plugins da Elgato são dela; não há como prometer os mesmos. Na 1.0: OBS (pronto no código), pedido HTTP e executar um programa já escolhido no computador |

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

Lista das janelas abertas com foco e fechamento exatos, câmeras (foco, exposição, balanço de branco) e funcionamento no Ubuntu.

## Revisão das funções atuais

| Função | Estado da verificação |
|---|---|
| Pareamento, PIN único, revogação | Testes automáticos e execução no Mac |
| Deck: teclas, páginas, pastas, perfis e gravação no computador | Testes automáticos e um teste real no emulador Android com um Mac: parear, criar, mover, abrir pasta e abrir app. Não testado em celular físico, no iPhone nem em Windows ou Ubuntu |
| Teclas que alternam | Testes automáticos e uso no emulador Android com um Mac |
| Perfil que acompanha o app | Testes automáticos e uso no emulador Android com um Mac: o perfil mudou ao abrir a Calculadora e voltou ao fechar. Não testado com Windows nem Ubuntu |
| Imagem própria na tecla | Testes automáticos e uso no emulador Android com um Mac, inclusive girando a tela ao escolher |
| OBS | Testes automáticos com um OBS simulado. Nunca testado com um OBS de verdade, em nenhum sistema |
| Ação aleatória | Testes automáticos |
| Temporizador | Testes automáticos e uso no emulador Android. Não testado em celular físico nem no iPhone |
| Cronômetro | Testes automáticos e tela vista no emulador Android. Não testado em celular físico nem no iPhone |
| Gravar macro | Testes automáticos; no emulador Android, uma macro foi gravada e repetida com um OBS simulado |
| Bloquear e suspender | Testes automáticos com computador simulado e tela vista no emulador Android. **Nunca executados de verdade, em nenhum sistema** |
| Toque duplo e segurar | Testes automáticos e uso no emulador Android |
| Tocar sons | Testes automáticos e execução no Mac com MP3 e WAV. Não testado no Windows nem no Ubuntu |
| Digitar texto | Só testes automáticos: no Mac foi testada apenas a recusa sem permissão |
| Apps abertos, fixados e instalados | Execução no Mac: 102 apps instalados em 0,2 s, todos com ícone |
| Áudio: leitura e nível | Execução no Mac |
| Pastas do usuário; acesso fora delas é recusado | Execução no Mac |
| Focar e fechar janelas | No Windows, teste com janelas reais no GitHub; no Mac, só com computador simulado, porque o teste real depende da permissão |
| Atalhos de teclado e mídia | Recusa sem permissão testada; envio real não |
| Câmeras | Só leitura do código nesta revisão |
| Windows | Testes no GitHub passaram, incluindo listar, focar e fechar janelas reais; o instalador foi instalado, aberto e atualizado por cima lá |
| Ubuntu | Testes no GitHub com janelas reais passaram no X11; o instalador foi instalado e aberto lá. No GNOME com Wayland o teste de janelas passou uma vez e falhou outra, ao focar uma janela; há uma correção escrita, ainda não confirmada |
| macOS no GitHub | Testes automáticos passaram |
| iPhone e iPad | O app compila e os testes automáticos dele passam no simulador; as telas não foram abertas |
| Instaladores e atualização | [Guia](instalar.md); o do Mac foi gerado; os do Windows e do Ubuntu foram instalados e abertos no GitHub, sem o código novo |

### Defeitos corrigidos

1. **Fechar o navegador** encerrava só uma janela no Windows e no Ubuntu. Agora fecha todas.
2. **Navegador errado:** pedir para fechar o Edge podia fechar um app com “edge” no nome, como “Knowledge”; e o Chromium, usado no lugar do Chrome no Ubuntu, não era reconhecido.
3. **Control + setas e outras teclas de navegação** no Mac iam sem a marca que o sistema espera, e podiam ser ignoradas.
4. **Ações de áudio lentas:** cada uma listava também as câmeras.
5. **Conexão esquecida aberta:** ao trocar de computador ou desconectar, o celular deixava a conexão antiga ativa e o agente continuava atendendo. Há teste novo, que falha sem a correção.
6. **“Não foi possível confirmar”** ao abrir um app pesado: o celular esperava 2,5 s. Agora espera 10 s.
7. **Motivo escondido:** o celular mostrava “Erro do agente (500)” em vez do motivo, por exemplo “Este navegador não está instalado”.
8. **Sistema errado:** computadores achados na rede eram salvos sempre como Mac. Agora o agente informa o sistema.
9. Textos do app que diziam “Mac” para qualquer computador, e uma mensagem do Mac que aparecia em inglês.

### Pendências conhecidas

| Pendência | Efeito |
|---|---|
| Comunicação sem criptografia na rede local | Em Wi‑Fi público, alguém pode capturar o acesso e os textos das teclas de digitar texto |
| Token do celular sem proteção do sistema | Quem acessar os dados do app pode usá-lo |
| Alguns símbolos em atalhos no Windows | Em teclados onde o símbolo exige Shift, a tecla sai errada |
| Texto das teclas sem proteção | Quem acessar o computador ou o celular pode lê-lo; não serve para senhas |
| OBS | Precisa estar aberto; modo portátil no Windows e porta ou senha passadas por linha de comando não são detectados; em **gravar** e **transmitir**, uma falha depois que o OBS aceita o pedido só aparece no estado da tecla |
| Suspender | O celular não acorda o computador. O Windows não confere se um app está impedindo a suspensão. Se a suspensão falhar depois da resposta ao celular, só o log do agente registra |
| Teclas que alternam | Se o estado mudar por fora, ou por outro celular, a tecla pode mostrar a vez errada |
| Alarme do temporizador | Só é garantido com o app aberto; no iPhone, a chave de silencioso pode calar o som |
| Pastas com mais de 200 itens | A lista é cortada sem aviso |
| Certificados da Apple e do Windows | Avisos de segurança na instalação |
| App sem CI | Os testes do app só rodam manualmente |
| Agente antigo, sem o deck | Perfis só no aparelho, e as teclas que agem no computador não funcionam até atualizar |
| Agente antigo, sem o OBS | As teclas do OBS pedem para atualizar o Control Desk no computador |

## Plano da 1.0

Cada etapa termina utilizável e só fecha depois de testada nos três sistemas.

1. **Provar a base.** Rodar os testes reais em Windows e Ubuntu pelo GitHub e testar janelas e atalhos no Mac com a permissão dada.
   **Em andamento:** Windows e Ubuntu passaram; falta testar no Mac com a permissão.
2. **O deck.** Teclas livres com título, ícone e cor; tamanho da grade; páginas, pastas e perfis; editor no celular; vibração. Usa as ações que já existem, incluindo atalhos e mídia. Imagem própria na tecla.
   **Pronto no código, falta testar** no celular e nos três sistemas.
3. **Ações.** Digitar texto, sequência com pausas, alternar, aleatória, toque duplo e segurar, sons, temporizador, cronômetro, gravar macro, bloquear e suspender, alternar saída de áudio.
   **Pronto no código, falta testar** no celular e nos três sistemas. Para alternar entre duas saídas de áudio, usa-se a tecla que alterna.
4. **Automático e integrações.** Perfil pelo app em foco, estados e informação ao vivo, botões giratórios para qualquer ação, OBS, pedido HTTP, exportar e importar.
   **Em andamento:** prontos no código o perfil pelo app em foco, que falta testar no celular físico, no iPhone e com Windows ou Ubuntu, e o OBS com estado ao vivo, que falta testar com um OBS de verdade. Faltam informação ao vivo para outras ações, botões giratórios para qualquer ação, pedido HTTP e exportar e importar.
5. **Lançamento.** Criptografia, projeto do iPhone, papel de parede e ícone animado, certificados, publicação.
   **Não começada.**

### Decisão: onde ficam os perfis

Quem usa escolhe, perfil por perfil:

- **No computador**, guardado pelo agente. Todos os aparelhos usam o mesmo perfil, a mudança chega na hora e trocar de aparelho não perde nada. Com o computador desligado, o celular mostra a última cópia.
- **Só neste aparelho.** Os outros não veem o perfil.

Dá para mover um perfil de um lugar para o outro. Em qualquer caso, as sequências rodam no computador, sem depender do Wi‑Fi no meio. A tela de apps abertos continua, separada do deck.

### Decisão: o que a macro grava

A macro grava o uso das **teclas do deck**, e não o teclado nem o mouse do computador. O Ubuntu com Wayland não permite isso, e gravar significaria observar tudo o que se digita. A decisão vale igual para Mac, Windows e Ubuntu.

## Fontes

Funções confirmadas nas páginas da Elgato: [o que é](https://www.elgato.com/us/en/explorer/products/stream-deck/what-is-a-stream-deck/), [aplicativo](https://www.elgato.com/us/en/s/stream-deck-app), [celular](https://www.elgato.com/us/en/s/stream-deck-mobile), [várias ações](https://www.elgato.com/us/en/explorer/products/stream-deck/how-to-use-multi-actions/), [pastas](https://www.elgato.com/us/en/explorer/products/stream-deck/how-to-use-folders-stream-deck/), [perfis automáticos](https://www.elgato.com/us/en/explorer/products/stream-deck/smart-profiles-stream-deck/), [perfis](https://docs.elgato.com/stream-deck/profiles/getting-started/).

Não confirmadas nessas páginas, incluídas por conhecimento geral do produto: toque duplo e segurar, alternar entre duas sequências, dois estados por tecla, bloquear e suspender, exportar e importar, vibração. A central de ajuda da Elgato recusou a leitura.
