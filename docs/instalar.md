# Instalar o Control Desk no computador

O celular e o computador precisam estar na mesma rede Wi‑Fi.

| Seu computador | Baixe |
|---|---|
| Mac (macOS 11 ou mais novo) | [ControlDesk-Mac.dmg](https://github.com/jhoglassx/control-desk/releases/latest/download/ControlDesk-Mac.dmg) |
| Windows 10 ou 11 | [ControlDesk-Windows.exe](https://github.com/jhoglassx/control-desk/releases/latest/download/ControlDesk-Windows.exe) |
| Ubuntu 22.04 ou mais novo | [ControlDesk-Ubuntu.deb](https://github.com/jhoglassx/control-desk/releases/latest/download/ControlDesk-Ubuntu.deb) |

## Mac

1. Abra o arquivo baixado e arraste **Control Desk** para **Aplicativos**.
2. Abra **Control Desk** em Aplicativos. A configuração aparece no navegador.
3. Clique em **Permitir**, depois em **Abrir Ajustes do Sistema**, e ligue a chave ao lado de Control Desk.

Se o Mac disser que não pode verificar o aplicativo, abra **Ajustes do Sistema → Privacidade e Segurança**, desça até o fim e clique em **Abrir Mesmo Assim**. Se ele perguntar sobre a rede local, clique em **Permitir**.

## Windows

1. Abra o arquivo baixado e clique em **Sim** quando o Windows pedir confirmação.
2. Clique em **Instalar** e depois em **Concluir**. A configuração aparece no navegador. Não há outra permissão.

Se aparecer “O Windows protegeu o computador”, clique em **Mais informações → Executar assim mesmo**.

## Ubuntu

1. Abra o arquivo baixado, clique em **Instalar** e digite sua senha.
2. Abra **Control Desk** no menu de aplicativos. A configuração aparece no navegador.
3. Se houver o aviso **Falta uma permissão**, salve o que estiver fazendo, clique em **Permitir e sair da sessão** e entre de novo.

## Conectar o celular

Abra o app no celular, toque em **Conectar computador**, depois em **Buscar computador na mesma rede**, escolha o seu e digite o PIN da página.

O Control Desk passa a iniciar junto com o computador. Para ver a configuração ou um novo PIN, abra **Control Desk** de novo.

No Android, depois do primeiro computador, o botão **Configurações** pede um PIN do próprio aparelho. O inicial é **8741**.

### Se o celular perder o computador

Quando o computador não responde por uns 4 segundos, o deck mostra **“Sem conexão com \<nome>. Procurando na rede…”**. Se o computador mudou de endereço, o app o encontra, reconecta sozinho e os seus decks continuam. Confira se o computador está ligado, com o Control Desk aberto e na mesma rede.

Isso precisa da versão nova do Control Desk no computador (2.x). Com uma versão antiga, conecte de novo com o PIN.

## Montar o seu deck

O deck é a tela inicial do app: uma grade de teclas que você monta como quiser.

1. Toque em **Criar deck** e escolha onde guardar: **No computador** (todos os seus celulares e tablets usam o mesmo) ou **Só neste aparelho**.
2. Toque no lápis para editar. Toque em uma tecla para escolher o que ela faz; segure uma tecla e toque em outro lugar para movê-la.
3. No nome do perfil, no alto da tela, você cria outros perfis. Em **Configurar este perfil** você escolhe quantas teclas cabem em cada página: um dos tamanhos prontos, ou de 1 a 6 colunas e de 1 a 10 linhas (contadas com o aparelho em pé). As teclas continuam na mesma ordem; as que não couberem voltam quando você aumentar. Com o aparelho deitado, a grade gira quando isso deixa as teclas maiores.

### Tocar, tocar duas vezes e segurar

Cada tecla pode fazer coisas diferentes em cada gesto. No editor da tecla, escolha **Tocar**, **Toque duplo** ou **Segurar** e adicione as ações. Uma tecla com toque duplo demora um instante para responder ao toque simples.

### Temporizador

Toque na tecla para começar ou pausar e segure para zerar (se você não colocou outra ação em **Segurar**). Quando o tempo acaba, aparece um aviso e o alarme toca no celular por até 1 minuto. Deixe o app aberto: com ele fechado ou em segundo plano, o alarme pode não tocar. No iPhone, a chave de silencioso pode calar o som.

### Cronômetro

Toque na tecla para começar ou pausar e segure para zerar (se você não colocou outra ação em **Segurar**). A contagem é feita no celular e recomeça do zero se o app for encerrado. Cada tecla pode ter um temporizador ou um cronômetro, não os dois.

### Gravar uma macro

Em vez de montar as ações uma a uma, você pode mostrar o que a tecla deve fazer:

1. No editor da tecla, adicione uma ação e escolha **Gravar macro: usar as teclas do deck**.
2. Use as teclas do deck na ordem desejada. **Elas funcionam de verdade no computador.**
3. Toque em **Concluir**, confira as ações e toque em **Salvar**.

As pausas entre um toque e outro são guardadas (até 5 segundos cada e 30 no total), com no máximo 50 ações. Pastas, páginas, perfis, temporizador e cronômetro funcionam durante a gravação, mas não entram na macro.

A macro **não grava o teclado nem o mouse do computador**. Foi uma escolha: para isso seria preciso observar tudo o que você digita, e o Ubuntu, na configuração padrão, nem permite.

### Bloquear ou suspender o computador

Escolha a ação **Bloquear ou suspender** e depois **Bloquear a tela** ou **Suspender o computador**.

- **O celular não acorda o computador.** Use o teclado ou o mouse dele.
- Suspender precisa ser a última ação da tecla. O computador suspende cerca de 1 segundo depois, e um segundo pedido em menos de 10 segundos é ignorado. Ele nunca é hibernado.
- O computador não pergunta nada. Se não puder suspender, o celular mostra o motivo, por exemplo quando o administrador não permite ou, no Mac e no Ubuntu, quando um aplicativo está impedindo.
- Em alguns computadores com Windows, a tela apaga, e é assim que a suspensão começa neles.

### Digitar um texto

A tecla escreve o texto onde o cursor estiver no computador. **Não use para senhas:** o texto fica guardado sem proteção.

- No Mac, é preciso a permissão de Acessibilidade (passo 3 da instalação).
- No Windows, janelas abertas como administrador podem ignorar o texto.
- No Ubuntu, alguns aplicativos só aceitam letras sem acento e sem emojis. O Control Desk avisa quando isso acontece.

### Tocar um som

O som toca no computador. Escolha um arquivo mp3 ou wav que esteja na sua pasta de usuário no computador. Toque na tecla de novo para parar, ou use a ação **Parar todos os sons**.

### Enviar um pedido para a casa inteligente

A ação **Enviar pedido HTTP** manda um aviso para um endereço, por exemplo para acender uma luz. Quem envia é o **computador**, não o celular.

Um exemplo com o Home Assistant: crie lá uma automação que comece por um “Webhook” e acenda a luz. Depois, no editor da tecla:

1. Escolha **Enviar pedido HTTP**.
2. Em **Endereço**, escreva algo como `http://endereco-da-sua-casa:8123/api/webhook/nome`, trocando pelo endereço da sua casa e pelo nome do webhook.
3. Marque **POST** e salve.

- Os tipos são GET, POST, PUT, PATCH e DELETE. Cabeçalhos (até 20) e conteúdo (até 16 KB) são opcionais.
- A tecla só dá certo se o endereço responder que aceitou, em até 10 segundos. Alguns serviços aceitam mesmo com o nome errado: confira se a luz mudou.
- Se o endereço mandar para outro lugar (redirecionamento), o Control Desk não vai atrás e mostra um erro, mesmo que o serviço já tenha agido. Use o endereço final.
- Endereços e chaves ficam guardados sem proteção. **Não envie a ninguém um perfil exportado que tenha chaves ou endereços secretos.**

Isso ainda não foi testado com um serviço de casa inteligente de verdade.

### Copiar, exportar e importar perfis

- **Duplicar:** em **Configurar este perfil**, toque em **Duplicar perfil**.
- **Exportar:** em **Configurar este perfil**, toque em **Exportar perfil** e escolha onde salvar o arquivo (`nome.controldesk.json`).
- **Importar:** no menu de perfis, ou no deck vazio, toque em **Importar perfil**, escolha o arquivo, confirme e diga onde guardar. Só importe de quem você confia: as teclas podem abrir programas, digitar e enviar pedidos.

O arquivo leva **tudo**, sem proteção: textos, endereços, imagens e chaves de pedidos HTTP. Ele pode ter até 16 MB.

A cópia e o perfil importado são independentes do original. Se o nome já existir, ganha um número ou “(cópia)”. O aplicativo que o perfil acompanha só vai junto se nenhum outro perfil já o usar. Em outro computador, confira as teclas que abrem aplicativos, tocam sons ou trocam de perfil.

### Controlar o OBS

Uma tecla pode trocar de cena, gravar, pausar a gravação, transmitir ao vivo, silenciar um áudio, mostrar ou esconder uma fonte da cena que está no ar, ligar a câmera virtual ou salvar um replay. A tecla mostra o que está acontecendo, como a cena atual, gravando ou ao vivo.

Você precisa do OBS 28 ou mais novo, no mesmo computador. No OBS, abra o menu **Ferramentas → Configurações do servidor WebSocket** e marque **Ativar servidor WebSocket**. Não é preciso digitar nada no celular: o Control Desk lê a configuração do próprio OBS, sem mudar nada. A senha não é enviada ao celular.

No editor da tecla, escolha a ação **OBS: gravar, transmitir, cenas**.

- O OBS precisa estar aberto.
- Ao tocar na tecla, o OBS pode mostrar uma notificação, se os alertas estiverem ligados nessa mesma janela de configurações.
- Para salvar um replay, inicie antes o buffer de replay no OBS.
- Fontes dentro de grupos não funcionam.
- Não funciona com o OBS em modo portátil no Windows, nem aberto com porta ou senha definidas por linha de comando.
- Em **Gravar** e **Transmitir**, o OBS pode aceitar o pedido e falhar depois. Confira se a tecla mostra que começou.

### Sortear uma ação

Com duas ou mais ações no mesmo toque, ligue **Sortear uma ação** no editor da tecla. Cada toque faz só uma delas, escolhida ao acaso; a mesma pode sair duas vezes seguidas. As pausas ficam de fora.

### Alternar a cada toque

Serve para uma tecla fazer uma coisa em um toque e outra no próximo, por exemplo trocar entre o fone e a caixa de som. No editor da tecla, ligue **Alternar a cada toque**. Em **2ª vez**, escolha as ações, o título, a imagem e a cor da segunda vez.

A tecla só muda de vez quando o toque funciona. Ela não confere como o computador está: se você trocar algo direto no computador, ou usar outro celular, a tecla pode mostrar a vez errada.

### Colocar uma imagem na tecla

No editor da tecla, toque em **Usar uma imagem** e escolha uma foto do celular. O app só vê a foto escolhida. Ela é recortada em formato quadrado e não tem animação.

### Perfil que acompanha o aplicativo

No nome do perfil, toque em **Configurar este perfil** e, em **Aparecer junto com um aplicativo**, escolha o aplicativo. Quando você usar esse aplicativo no computador, o perfil aparece no celular. Nos outros aplicativos, volta o último perfil que você escolheu.

- O celular precisa estar conectado ao computador.
- O perfil não troca enquanto você está editando, nem quando nenhum aplicativo está em uso (por exemplo, na área de trabalho).
- No Windows, escolha o aplicativo na lista **Abertos agora**, com ele aberto. É a forma mais segura de funcionar.

Se o app pedir para atualizar o Control Desk no computador, atualize: versões antigas não guardam os perfis nem executam as teclas.

## Atualizar

Quando sair uma versão nova, a página de configuração abre sozinha. Clique em **Atualizar agora**. O Windows pede confirmação e o Ubuntu pede sua senha. Os celulares continuam conectados.

No Ubuntu, depois da atualização que traz o **Digitar texto**, saia da sessão e entre de novo uma vez.

## Remover

- **Mac:** na página de configuração, clique em **Encerrar o Control Desk** e arraste **Control Desk** de Aplicativos para o Lixo.
- **Windows:** Configurações → Aplicativos → Control Desk → Desinstalar.
- **Ubuntu:** `sudo apt remove control-desk`, ou pelo App Center.
