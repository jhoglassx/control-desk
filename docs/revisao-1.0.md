# Revisão para a versão 1.0

**Meta da 1.0:** o celular ou tablet funciona como um Stream Deck completo para Mac, Windows e Ubuntu.

Revisão de 29/12/2026, feita lendo o código do app e do agente e executando o que era seguro em um Mac. Nada foi executado em Windows ou Ubuntu.

## Resultado

O que existe hoje é um bom **controle de aplicativos, janelas, áudio e câmeras**. Ainda **não é um Stream Deck**: falta a base dele, que é uma grade de teclas em que o usuário coloca qualquer ação, com páginas, pastas e perfis. O agente já tem boa parte das ações; o maior trabalho está no app e no formato das teclas.

## Comparação com o Stream Deck

✅ existe · 🟡 parcial · ❌ falta. “Existe” quer dizer código pronto; o que foi testado está na seção seguinte.

### Teclas e organização

| Função | Control Desk | O que falta |
|---|---|---|
| Grade de teclas | 🟡 | A grade mostra apps e alguns atalhos; falta tecla livre com qualquer ação |
| Tamanho da grade | 🟡 | Há teclas 1×1 a 2×2; falta escolher linhas e colunas |
| Título, ícone, cor e imagem por tecla | ❌ | Só o nome dos atalhos e o ícone do app |
| Ícone animado | ❌ | |
| Tecla com dois estados (ligado/desligado) | 🟡 | Só mudo, microfone e app ativo |
| Tecla com informação ao vivo | 🟡 | Volume e estado de dispositivos |
| Toque, toque duplo e segurar com ações diferentes | ❌ | |
| Páginas, deslizando | ❌ | |
| Pastas | ❌ | |
| Perfis | ❌ | |
| Perfil que muda com o app em foco | ❌ | O agente já informa o app em foco |
| Exportar, importar e copiar perfis | ❌ | |

### Ações

| Função | Control Desk | O que falta |
|---|---|---|
| Abrir app, projeto ou arquivo | ✅ | |
| Fechar app ou janela | ✅ | |
| Abrir site | ✅ | |
| Atalho de teclado | 🟡 | Pronto no agente; falta a tecla no app |
| Tocar/pausar, próxima, anterior | 🟡 | Pronto no agente; falta a tecla no app |
| Volume, mudo, microfone | ✅ | |
| Trocar saída e entrada de áudio | ✅ | Falta uma tecla que alterne entre duas |
| Digitar um texto | ❌ | |
| Várias ações em sequência, com pausas | ❌ | |
| Alternar entre duas sequências | ❌ | |
| Ação aleatória | ❌ | |
| Efeitos sonoros | ❌ | |
| Cronômetro na tecla | ❌ | |
| Bloquear a tela, suspender | ❌ | |
| Botões giratórios | 🟡 | Volume e microfone; faltam outras ações |

### Integrações

| Função | Control Desk | Observação |
|---|---|---|
| OBS (cena, gravação, transmissão, fontes) | ❌ | O OBS tem uma interface local própria para isso |
| Plugins e loja | ❌ | A loja e os plugins da Elgato são dela; não há como prometer os mesmos. Na 1.0: OBS, pedido HTTP e executar um programa já escolhido no computador |

### Celular

| Função | Control Desk | O que falta |
|---|---|---|
| Android | ✅ | |
| iPhone e iPad | 🟡 | O código compila; falta o projeto Xcode e testar em aparelho |
| Vários computadores | ✅ | |
| Vários celulares no mesmo computador | ✅ | Cada um tem a própria grade |
| Tela sempre ligada, modo painel | ✅ | Android |
| Vibrar ao tocar | ❌ | |
| Papel de parede | ❌ | |

### O que já vai além

Lista das janelas abertas com foco e fechamento exatos, câmeras (foco, exposição, balanço de branco) e funcionamento no Ubuntu.

## Revisão das funções atuais

| Função | Estado da verificação |
|---|---|
| Pareamento, PIN único, revogação | Testes automáticos e execução no Mac |
| Apps abertos, fixados e instalados | Execução no Mac: 102 apps instalados em 0,2 s, todos com ícone |
| Áudio: leitura e nível | Execução no Mac |
| Pastas do usuário; acesso fora delas é recusado | Execução no Mac |
| Focar e fechar janelas | Regras testadas com computador simulado; falta teste real, que depende da permissão |
| Atalhos de teclado e mídia | Recusa sem permissão testada; envio real não |
| Câmeras | Só leitura do código nesta revisão |
| Windows e Ubuntu | Compilam sem avisos; **nunca executados** |
| Instaladores e atualização | [Guia](instalar.md); só o do Mac foi gerado |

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
| Comunicação sem criptografia na rede local | Em Wi‑Fi público, alguém pode capturar o acesso. Importa mais quando houver “digitar texto” |
| Token do celular sem proteção do sistema | Quem acessar os dados do app pode usá-lo |
| Alguns símbolos em atalhos no Windows | Em teclados onde o símbolo exige Shift, a tecla sai errada |
| Pastas com mais de 200 itens | A lista é cortada sem aviso |
| Certificados da Apple e do Windows | Avisos de segurança na instalação |
| App sem CI | Os testes do app só rodam manualmente |

## Plano da 1.0

Cada etapa termina utilizável e só fecha depois de testada nos três sistemas.

1. **Provar a base.** Rodar os testes reais em Windows e Ubuntu pelo GitHub e testar janelas e atalhos no Mac com a permissão dada.
2. **O deck.** Teclas livres com título, ícone e cor; tamanho da grade; páginas, pastas e perfis; editor no celular; vibração. Usa as ações que já existem, incluindo atalhos e mídia.
3. **Ações.** Digitar texto, sequência com pausas, alternar, aleatória, toque duplo e segurar, sons, cronômetro, bloquear e suspender, alternar saída de áudio.
4. **Automático e integrações.** Perfil pelo app em foco, estados e informação ao vivo, botões giratórios para qualquer ação, OBS, pedido HTTP, exportar e importar.
5. **Lançamento.** Criptografia, projeto do iPhone, papel de parede e ícone animado, certificados, publicação.

### Decisão proposta: onde ficam os perfis

**No computador**, guardados pelo agente. Assim todos os celulares usam os mesmos perfis, trocar de aparelho não perde nada, as sequências rodam sem depender do Wi‑Fi no meio e, depois, dá para editar também pelo navegador do computador. O custo é que o celular só mostra o deck com o computador ligado, o que já vale para qualquer tecla.

A tela atual de apps abertos continua, como uma página especial do deck.

## Fontes

Funções confirmadas nas páginas da Elgato: [o que é](https://www.elgato.com/us/en/explorer/products/stream-deck/what-is-a-stream-deck/), [aplicativo](https://www.elgato.com/us/en/s/stream-deck-app), [celular](https://www.elgato.com/us/en/s/stream-deck-mobile), [várias ações](https://www.elgato.com/us/en/explorer/products/stream-deck/how-to-use-multi-actions/), [pastas](https://www.elgato.com/us/en/explorer/products/stream-deck/how-to-use-folders-stream-deck/), [perfis automáticos](https://www.elgato.com/us/en/explorer/products/stream-deck/smart-profiles-stream-deck/), [perfis](https://docs.elgato.com/stream-deck/profiles/getting-started/).

Não confirmadas nessas páginas, incluídas por conhecimento geral do produto: toque duplo e segurar, alternar entre duas sequências, dois estados por tecla, bloquear e suspender, exportar e importar, vibração. A central de ajuda da Elgato recusou a leitura.
