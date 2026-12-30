# Features do Control Desk

“Implementada” significa que há código no repositório, não que foi validada em dispositivo real. O estado de teste do agente em cada sistema está no [README do agente](../desktop-agent/README.md#funções-por-sistema).

## Prontas no código

| Feature | O que está implementado | Onde |
|---|---|---|
| Deck | Tela inicial do celular: teclas com título, cor e emoji ou ícone do app; de 1 a 6 colunas e de 1 a 10 linhas (com o aparelho em pé), além dos tamanhos prontos; páginas, pastas e perfis; editor | App |
| Tocar, tocar duas vezes e segurar | Cada tecla tem ações separadas para cada gesto | App |
| Alternar a cada toque | A tecla tem duas vezes, cada uma com ações, título, imagem e cor; só troca se o toque funcionou. Cada celular guarda a sua vez, sem ler o estado do computador | App |
| Imagem própria na tecla | Foto escolhida no celular, recortada em quadrado de 192 px, sem animação, guardada no perfil | App |
| Perfil que acompanha o app | O perfil aparece quando o app ligado a ele está em uso no computador; usa a conexão ao vivo | App (o agente não mudou) |
| OBS Studio | Trocar de cena, gravar, pausar, transmitir ao vivo, silenciar um áudio, mostrar ou esconder uma fonte da cena no ar, câmera virtual e salvar replay; as teclas mostram cena atual, gravando, pausado, ao vivo, mudo e câmera virtual ligada. OBS 28 ou mais novo, sem digitar nada no app | App e agente nos três sistemas |
| Ação aleatória | Em um toque com duas ou mais ações, **Sortear uma ação** faz só uma a cada vez; as pausas ficam fora e a mesma pode repetir | App |
| Temporizador | Contagem regressiva no celular: tocar inicia ou pausa, segurar zera (se a tecla não tiver ações de segurar); aviso em qualquer tela e alarme de até 1 minuto | App |
| Cronômetro | Conta o tempo no celular: tocar inicia ou pausa, segurar zera (se a tecla não tiver ações de segurar). Um temporizador ou cronômetro por tecla | App |
| Gravar macro | No editor, **Gravar macro: usar as teclas do deck**: as teclas usadas funcionam de verdade e viram ações da tecla editada, com as pausas entre elas (até 5 s cada, 30 s no total, 50 ações). Não grava o teclado nem o mouse do computador, [por decisão](revisao-1.0.md#decisão-o-que-a-macro-grava) | App |
| Bloquear ou suspender | Bloqueia a tela ou suspende o computador (nunca hiberna). Suspender é a última ação; o celular recebe a resposta e o computador suspende 1 s depois. O celular não o acorda | App e agente nos três sistemas |
| Digitar texto | Escreve o texto da tecla na janela em foco no computador | App e agente nos três sistemas |
| Sons | Toca no computador um mp3 ou wav da pasta do usuário; tocar de novo para; há uma ação para parar todos | App e agente nos três sistemas |
| Ações das teclas | Abrir e fechar app, site, pedido HTTP, atalho ou mídia, texto, som, parar sons, OBS, bloquear ou suspender, temporizador, cronômetro, volume, microfone, saída de áudio, troca de microfone, pausa, pasta, página e perfil; várias em ordem | App e agente |
| Perfis compartilhados | No computador (mesmos em todos os aparelhos, atualizados na hora) ou só no aparelho; dá para mover | App e agente |
| Exportar, importar e copiar perfis | **Duplicar perfil** e **Exportar perfil** em **Configurar este perfil**; **Importar perfil** no menu de perfis e no deck vazio. O arquivo `.controldesk.json` leva tudo, inclusive chaves de pedidos HTTP, sem proteção | App |
| Enviar pedido HTTP | O computador envia GET, POST, PUT, PATCH ou DELETE, com cabeçalhos e conteúdo, por exemplo para casa inteligente | App e agente nos três sistemas |
| Vários computadores | Um deck por computador; trocar no menu do perfil. Parear de novo atualiza a mesma entrada | App |
| Pareamento | PIN de seis dígitos de uso único, busca na rede e token por aparelho | App e agente |
| Reencontrar o computador | Se o endereço mudar, o app procura na rede, confirma quem é por `/identify` e reconecta, mantendo os decks. Exige o agente 2.x | App e agente |
| Abrir e fechar aplicativos | Escolha entre os instalados, com ícones | App e agente nos três sistemas |
| Abrir site | No navegador padrão do computador | App e agente nos três sistemas |
| Áudio | Volume, microfone, mudo e dispositivo padrão | App e agente nos três sistemas |
| Atalhos de teclado e mídia | Por teclas do deck | App e agente |
| Tempo real | O WebSocket avisa mudo, OBS, perfis alterados e aplicativos abertos; reconexão automática | App e agente |
| Configuração do agente | Página local com PIN, permissões, aparelhos conectados e início automático | Agente nos três sistemas |
| Painel dedicado | Activity apta a HOME/launcher e PIN local para abrir configuração | Android |
| Diagnóstico | Kermit e Crashlytics | Android |

## Parcial

- **iOS:** fontes comuns, target e controller existem; faltam projeto Xcode e validação em dispositivo.
- **Distribuição do agente:** instaladores e atualização com um clique existem nos três sistemas; nenhuma versão foi publicada ainda.
- **Testes:** o CI cobre o agente; o app ainda não tem CI nem E2E.
- **Temporizador:** foi usado no emulador e em um celular Android de verdade. O alarme só é garantido com o app aberto, e no iPhone a chave de silencioso pode calar o som.
- **Cronômetro e gravação de macro:** passam nos testes automáticos e as telas foram vistas no emulador Android; uma macro foi gravada e repetida com um OBS simulado. Os dois também funcionaram em um celular Android de verdade: a macro gravou dois pedidos HTTP com a pausa entre eles e os repetiu. Nenhum dos dois foi testado no iPhone.
- **Bloquear e suspender:** passam nos testes automáticos, com computador simulado, e a tela foi vista no emulador Android. **Nunca foram executados de verdade, em nenhum sistema.** Limites no [README do agente](../desktop-agent/README.md#bloquear-e-suspender).
- **Alternar, imagem própria e perfil que acompanha o app:** passam nos testes automáticos e foram usados no emulador Android com um Mac. Os três também funcionaram em um celular Android de verdade. Não testados no iPhone (só compila) nem com Windows ou Ubuntu. No Windows, escolha o app em “Abertos agora”: o nome no Menu Iniciar pode ser diferente do programa aberto.
- **Digitar texto e sons:** os sons tocaram de verdade no Mac, em MP3 e WAV. Digitar texto funcionou em janelas reais no Windows e no Ubuntu (X11), pelo GitHub; no Mac, só nos testes automáticos. Os sons não tocaram de verdade no Windows nem no Ubuntu. Limites no [README do agente](../desktop-agent/README.md#permissões).
- **OBS:** só foi testado com um OBS simulado, nunca com o verdadeiro, em nenhum sistema. Não vê fontes dentro de grupos, o modo portátil no Windows nem porta ou senha passadas por linha de comando. Limites no [README do agente](../desktop-agent/README.md#obs-studio).
- **Grade livre, exportar, importar e copiar:** passam nos testes automáticos; no emulador Android, a grade foi trocada, um perfil foi duplicado, exportado para arquivo e importado de volta. Tudo isso também funcionou em um celular Android de verdade. Arquivos não testados no iPhone.
- **Pedido HTTP:** passa nos testes automáticos e, do emulador e de um celular Android com um Mac, chegou a um servidor de teste local. Não testado com um serviço de casa inteligente de verdade; no Windows e no Ubuntu, só conferido pelo compilador. Limites no [README do agente](../desktop-agent/README.md#pedido-http).
- **Testes atuais:** 73 no app (Android e regras comuns), 70 no simulador do iPhone (a maioria repete os do Android) e, no agente, 29 de unidade e 17 de integração, todos sem falha no Mac em 30/12/2026.
- **Uso em celular:** Em 30/12/2026 o deck foi usado em um Galaxy S23 com Android 17, com o agente de teste no Mac: parear, importar, exportar, copiar, mudar a grade, girar a tela, tocar, tocar duas vezes, segurar, alternar, temporizador, cronômetro, pedido HTTP e queda do agente. Pela rede Wi‑Fi foram testados a busca do computador, o pareamento, as teclas, a macro e o perfil que acompanha o app. A busca achou o Mac em cinco de seis tentativas; a causa da falha não foi encontrada. Esses testes são anteriores à remoção da antiga tela de janelas e controles.
- **Endereço que muda:** em 30/12/2026, em um Galaxy S23 com Android 17 e o agente de teste no Mac, o app reencontrou o computador nas quatro vezes em que ele trocou de porta: três em cerca de 2 s e uma em 17 s. No emulador, notou em 27 s um computador que parou de responder. Falta testar com troca real de IP e no iPhone.
- **Agente antigo:** sem `/identify`, o app não reencontra o computador quando o endereço muda; é preciso parear de novo.
- **GitHub:** o deck das etapas anteriores já foi enviado, e os testes passaram lá no Mac, no Windows e no Ubuntu (X11 e GNOME com Wayland). A etapa atual ainda não foi enviada.
- **Deck:** passa nos testes automáticos e funcionou no emulador e em um celular Android com um Mac; falta testar no iPhone e com Windows ou Ubuntu.

## Não implementadas

- No deck: imagem animada e estados das teclas lidos do computador além do mudo e do OBS.
- Executar um programa já escolhido no computador.
- Outras integrações prontas (Twitch, Spotify etc.; casa inteligente só por pedido HTTP), plugins e loja: ver a [revisão para a 1.0](revisao-1.0.md).
- TLS na LAN e armazenamento protegido do token no celular.
- Pareamento por QR.
- Certificados de assinatura para macOS e Windows.

As próximas entregas estão no [roadmap](roadmap.md) e os módulos na [arquitetura](architecture.md).
