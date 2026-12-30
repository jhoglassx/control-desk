# Agente nativo (Rust)

Agente do Control Desk para macOS, Windows e Linux/Ubuntu, com as mesmas funções nos três. Estado: **alfa**.

## Funções por sistema

✅ testado em execução · 🔨 implementado e compilado, ainda não testado em máquina real

| Função | macOS | Windows | Ubuntu |
|---|---|---|---|
| Pareamento, HTTP e WebSocket | ✅ | 🔨 | 🔨 |
| Apps abertos e instalados, com ícones, e app em uso | ✅ | 🔨 | 🔨 |
| Focar e fechar um aplicativo | 🔨 | ✅ no CI | ✅ no CI no X11, 🔨 GNOME/Wayland |
| Abrir app, projeto ou endereço | 🔨 | 🔨 | 🔨 |
| Volume, microfone e dispositivo padrão | ✅ leitura e volume, 🔨 restante | 🔨 | 🔨 |
| Atalhos de teclado e teclas de mídia | 🔨 | 🔨 | 🔨 |
| Deck: perfis guardados e teclas com várias ações | 🔨 | 🔨 | 🔨 |
| Digitar texto | 🔨 | 🔨 | 🔨 |
| Tocar sons (mp3 e wav) e parar | 🔨 | 🔨 | 🔨 |
| Enviar pedido HTTP | ✅ com servidor de teste local | 🔨 | 🔨 |
| OBS Studio (só testado com um OBS simulado) | 🔨 | 🔨 | 🔨 |
| Bloquear a tela e suspender (nunca executados de verdade) | 🔨 | 🔨 | 🔨 |
| Iniciar com o computador | 🔨 | 🔨 | 🔨 |
| Atualização com um clique | ✅ troca do app, 🔨 download de versão publicada | 🔨 | 🔨 |

Os testes de `tests/live.rs` abrem, focam e fecham janelas reais. O workflow `desktop-agent` os executa no Windows, no X11 e no GNOME/Wayland. No GitHub, já com o deck das etapas anteriores, eles passaram no Windows e no X11; no GNOME/Wayland, antes do deck, passaram uma vez e falharam outra, ao focar uma janela, e com a correção passaram de novo. Os testes do macOS também passaram, e os instaladores do Windows e do Ubuntu foram instalados e abertos lá (o do Windows também atualizou por cima de si mesmo). O código desta última etapa para Windows e Linux só foi conferido pelo compilador; no Mac passam os 29 testes de unidade e os 17 de integração (um teste, que precisa de uma imagem de disco, fica ignorado). O teste que digita texto em uma janela real passou no Windows e no X11, pelo GitHub. No resto do deck, os testes automáticos passam, e ele foi usado com o app só com o agente no Mac.

## Deck

- `GET /deck` e `PUT /deck` guardam os perfis que os celulares compartilham, em `~/.control-desk/deck.json`. Cada gravação informa a `revision`; se outra chegou antes, a resposta é `409`. Os conectados recebem a mensagem `deck` pelo WebSocket.
- `POST /deck/run` executa as ações em ordem: até 50, com no máximo 30 segundos de pausas. Todas são conferidas antes de começar.
- `text` digita até 2.000 caracteres na janela em foco; nova linha é Enter. O texto fica guardado sem proteção em `deck.json`: não serve para senhas.
- `sound` toca um mp3 ou wav que esteja na pasta do usuário; o mesmo arquivo de novo para, e até 8 tocam juntos. `stop_sounds` para todos. No Ubuntu, mp3 usa o `mpg123` (instalado pelo `.deb`) e wav o `paplay`.
- `POST /files/browse` aceita `extensions` (opcional) para listar só esses arquivos, além das pastas.
- O agente anuncia os recursos `deck`, `text`, `sounds`, `obs`, `system`, `http` e `identify` em `/health`. Os perfis podem somar até 16 MiB.

## Pedido HTTP

O passo `http` de `/deck/run` leva o endereço em `value` e, em `extra`, um JSON com `method`, `headers` (linhas `Nome: valor`) e `body`; `extra` vazio é um GET simples.

- GET, POST, PUT, PATCH e DELETE; endereço `http` ou `https` de até 2.000 caracteres; até 20 cabeçalhos e 16 KB de conteúdo.
- Sem `Content-Type`, o agente usa `application/json` quando o conteúdo é JSON e texto simples nos outros casos.
- Limite de 10 s. Só resposta 2xx é sucesso; o corpo da resposta é descartado.
- Redirecionamentos não são seguidos, para não entregar chaves a outro endereço: a tecla mostra erro, mesmo que o serviço já tenha agido.
- Usa o curl do sistema (o `.deb` depende dele). Os dados vão pela entrada padrão: nada secreto aparece na linha de comando, no log ou nas mensagens de erro.
- Endereço e chaves ficam sem proteção em `deck.json`.
- Testado com um servidor local no Mac; nunca com um serviço de casa inteligente de verdade.

## Bloquear e suspender

O passo `system` de `/deck/run` leva `lock` ou `sleep` em `value`. Nada é perguntado a quem está no computador.

- `sleep` precisa ser o último passo. O agente responde ao celular e suspende 1 s depois; outro pedido em menos de 10 s é ignorado. Nunca hiberna. Uma falha depois da resposta só vai para o log.
- A suspensão é recusada, com o motivo, quando o computador não a oferece ou o administrador não permite. No Mac e no Ubuntu também é recusada quando um aplicativo a está impedindo; no Windows isso não é conferido.
- No Windows com Modern Standby, o agente só apaga a tela, o que inicia o modo de espera, sem essas conferências.
- No Mac, o bloqueio usa uma função interna do sistema; se ela falhar, o agente tenta o atalho Control+Command+Q, que depende da Acessibilidade.
- O celular não acorda o computador.
- Nunca foram executados de verdade, em nenhum sistema.

## OBS Studio

Exige OBS 28 ou mais novo. No OBS: **Ferramentas → Configurações do servidor WebSocket → Ativar servidor WebSocket**. O agente lê porta e senha no arquivo de configuração do OBS do mesmo computador e conecta só a `127.0.0.1`. A senha nunca vai para o celular nem para o log, e o arquivo não é alterado.

- O passo `obs` de `/deck/run` leva o comando em `value` (`scene`, `record`, `record_pause`, `stream`, `mute`, `source`, `virtual_camera`, `replay_save`) e o alvo (cena, áudio ou fonte) em `extra`.
- `GET /obs` devolve cenas, fontes, áudios e estado. A mensagem `obs` do WebSocket avisa as mudanças.
- O OBS precisa estar aberto. `source` vale para a cena no ar; fontes dentro de grupos não são suportadas. `replay_save` exige o buffer de replay iniciado.
- `record` e `stream` dão certo quando o OBS aceita o pedido; uma falha posterior só aparece no estado.
- Não são detectados o OBS em modo portátil no Windows nem porta e senha passadas por linha de comando.
- O OBS pode mostrar uma notificação quando o agente conecta, se os alertas estiverem ligados na janela do servidor WebSocket.
- Testado somente com um OBS simulado.

## Permissões

- **macOS:** Acessibilidade, para janelas, atalhos e digitar texto.
- **Windows:** nenhuma além da confirmação do instalador, que libera o firewall só para a rede local. Janelas de programas abertos como administrador só respondem se o agente também estiver como administrador, e podem ignorar o texto digitado.
- **Ubuntu com Wayland (padrão):** o botão instala uma pequena extensão do GNOME e abre a saída da sessão; ela vale no próximo login. Depois de atualizar o agente, saia da sessão e entre de novo uma vez para carregar a extensão nova. Alguns aplicativos aceitam só texto sem acentos e sem emojis, e o agente avisa. Em X11 nada é necessário. Outros ambientes em Wayland não são suportados para janelas.

## Uso

```bash
cargo run                      # inicia e abre a configuração em http://127.0.0.1:8741
cargo test                     # testes seguros, não alteram o computador
cargo test --test live -- --ignored   # abre e fecha janelas reais (Windows e Linux)
packaging/macos/build-dmg.sh   # gera target/ControlDesk-Mac.dmg
```

### Quem tem o agente antigo (1.x) no Mac

Ao abrir o novo em Aplicativos, ele desliga o serviço antigo, que usa a mesma porta, e mantém os celulares pareados. Depois, o usuário pode jogar `ControlDeskAgent.app` no Lixo. Para voltar atrás, renomeie `~/Library/LaunchAgents/com.controldesk.agent.plist.old` para `.plist` e reinicie. Esta troca ainda não foi testada com o agente 1.x real.

Em desenvolvimento, use `CONTROL_DESK_PORT=8742` para rodar os dois lado a lado.

## Publicar uma versão

1. Mude `version` em `Cargo.toml` (ex.: `2.0.0`) e atualize o `Cargo.lock` com `cargo check`.
2. Envie a tag `agent-v2.0.0`. O workflow `desktop-agent` testa, gera os três instaladores e publica. Se um teste falhar, nada é publicado.

Versões com sufixo (`2.0.0-alpha.1`) saem como prévia e não são oferecidas a quem já instalou.

Sem certificado, o Mac bloqueia a primeira abertura e pede Acessibilidade de novo após cada atualização; o Windows mostra um aviso. Para o Mac, crie os segredos `APPLE_CERTIFICATE` (.p12 em base64), `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGN_IDENTITY`, `APPLE_ID`, `APPLE_TEAM_ID` e `APPLE_APP_PASSWORD`.

## Segurança

- A configuração só responde ao próprio computador, com verificação de `Host` e `Origin`.
- `POST /identify` deixa o celular reconhecer o computador quando o endereço muda, antes de enviar o token. O celular manda um código aleatório e recebe uma prova (HMAC-SHA256) para cada aparelho pareado. Não protege contra alguém na mesma rede que repasse as mensagens ao computador verdadeiro.
- O PIN vale 10 minutos e para um único aparelho. Tokens são guardados como hash e podem ser removidos um a um.
- Atualizações vêm só das versões deste repositório, por HTTPS e com SHA-256 conferido, e só são instaladas após o clique no computador.
- Celulares já pareados com o agente antigo são importados na primeira execução.
- Títulos de janelas, caminhos, PIN e tokens não vão para o log, que é local e limitado a cerca de 2 MB.
- O tráfego na rede local ainda não é criptografado: use somente em redes confiáveis.

## Organização

`src/agent.rs` contém as regras comuns. `src/platform/mod.rs` define o que cada sistema precisa oferecer; uma função nova só compila quando existe nos três.
