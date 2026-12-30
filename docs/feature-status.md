# Features do Control Desk

“Implementada” significa que há código no repositório, não que foi validada em dispositivo real. O estado de teste do agente em cada sistema está no [README do agente](../desktop-agent/README.md#funções-por-sistema).

## Prontas no código

| Feature | O que está implementado | Onde |
|---|---|---|
| Deck | Tela inicial do celular: teclas com título, cor e emoji ou ícone do app; 6, 8, 15, 24 ou 32 por página; páginas, pastas e perfis; editor | App |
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
| Ações das teclas | Abrir e fechar app, site, atalho ou mídia, texto, som, parar sons, OBS, bloquear ou suspender, temporizador, cronômetro, volume, microfone, saída de áudio, troca de microfone, pausa, pasta, página e perfil; várias em ordem | App e agente |
| Perfis compartilhados | No computador (mesmos em todos os aparelhos, atualizados na hora) ou só no aparelho; dá para mover | App e agente |
| Desk remoto | Launchers persistentes por aplicativo, seleção das janelas, foco otimista e vários computadores | App |
| Pareamento | PIN de seis dígitos de uso único, busca na rede e token por aparelho | App e agente |
| Apps e janelas | Abrir, focar e fechar por janela, com título, monitor e estado ativo; apps fixados e instalados com ícones | Agente nos três sistemas |
| Navegador | Abrir endereço, fechar navegador, próxima/anterior aba e seleção pela aba visível | Agente nos três sistemas |
| Áudio | Volume, microfone, mute e dispositivo padrão | Agente nos três sistemas |
| Câmeras | Foco, exposição, balanço de branco e ligar/desligar conforme sistema e driver | [Dispositivos](device-shortcuts.md) |
| Atalhos de teclado e mídia | Tecla do deck, `POST /input/hotkey` e mensagem `hotkey` | App e agente |
| Tempo real | WebSocket com snapshots, eventos, ACK/erro e reconexão; fallback HTTP | App e agente |
| Grade | Reordenar, redimensionar (1×1, 2×1, 2×2, 1×2), favoritos e projetos; ícones em cache | App |
| Configuração do agente | Página local com PIN, permissões, aparelhos conectados e início automático | Agente nos três sistemas |
| Painel dedicado | Activity apta a HOME/launcher e PIN local para abrir configuração | Android |
| Diagnóstico | Kermit e Crashlytics | Android |

## Parcial

- **iOS:** fontes comuns, target e controller existem; faltam projeto Xcode e validação em dispositivo.
- **Distribuição do agente:** instaladores e atualização com um clique existem nos três sistemas; nenhuma versão foi publicada ainda.
- **Testes:** o CI cobre o agente; o app ainda não tem CI nem E2E.
- **Temporizador:** foi usado no emulador Android. O alarme só é garantido com o app aberto, e no iPhone a chave de silencioso pode calar o som.
- **Cronômetro e gravação de macro:** passam nos testes automáticos e as telas foram vistas no emulador Android; uma macro foi gravada e repetida com um OBS simulado. Não testados em celular físico nem no iPhone.
- **Bloquear e suspender:** passam nos testes automáticos, com computador simulado, e a tela foi vista no emulador Android. **Nunca foram executados de verdade, em nenhum sistema.** Limites no [README do agente](../desktop-agent/README.md#bloquear-e-suspender).
- **Alternar, imagem própria e perfil que acompanha o app:** passam nos testes automáticos e foram usados no emulador Android com um Mac. Não testados em celular físico, no iPhone (só compila) nem com Windows ou Ubuntu. No Windows, escolha o app em “Abertos agora”: o nome no Menu Iniciar pode ser diferente do programa aberto.
- **Digitar texto e sons:** os sons tocaram de verdade no Mac, em MP3 e WAV. Digitar texto só passou nos testes automáticos. No Windows e no Ubuntu, nenhum dos dois rodou de verdade. Limites no [README do agente](../desktop-agent/README.md#permissões).
- **OBS:** só foi testado com um OBS simulado, nunca com o verdadeiro, em nenhum sistema. Não vê fontes dentro de grupos, o modo portátil no Windows nem porta ou senha passadas por linha de comando. Limites no [README do agente](../desktop-agent/README.md#obs-studio).
- **Testes atuais:** passam os 159 testes do app e, no Mac, os 24 de unidade e 17 de integração do agente. O código atual do agente para Windows e Linux só foi conferido pelo compilador. O app não foi testado em celular físico.
- **Deck:** passa nos testes automáticos e funcionou no emulador Android com um Mac; falta testar em celular físico, no iPhone e com Windows ou Ubuntu.

## Não implementadas

- No deck: imagem animada e estados das teclas lidos do computador além do mudo e do OBS.
- Outras integrações (Twitch, Spotify, casa inteligente etc.), plugins e loja: ver a [revisão para a 1.0](revisao-1.0.md).
- TLS na LAN e armazenamento protegido do token no celular.
- Pareamento por QR.
- Certificados de assinatura para macOS e Windows.

As próximas entregas estão no [roadmap](roadmap.md) e os módulos na [arquitetura](architecture.md).
