# Control Desk — Roadmap

O que já existe está em [feature-status.md](feature-status.md).

## Versão 1.0

A meta é um Stream Deck completo no celular, para Mac, Windows e Ubuntu. A comparação função a função e o plano em cinco etapas estão na [revisão para a 1.0](revisao-1.0.md):

1. Provar a base em Windows, Ubuntu e Mac.
2. O deck: teclas livres, grade de tamanho livre, páginas, pastas, perfis, editor e imagem própria na tecla. *Pronto no código, falta testar.*
3. Ações: texto, sons, temporizador, cronômetro, toque duplo, segurar, alternar (inclusive entre duas saídas de áudio), ação aleatória, gravar macro (com as teclas do deck), bloquear e suspender. *Prontos no código (a sequência com pausas também), falta testar; os sons só rodaram no Mac, o texto ainda não rodou de verdade e bloquear e suspender nunca foram executados.*
4. Perfil pelo app em foco (*pronto no código, falta testar*), OBS (*pronto no código, testado só com um OBS simulado*), pedido HTTP (*pronto no código, testado só com um servidor local*), exportar, importar e copiar perfis (*pronto no código, falta testar no iPhone*), reencontrar o computador quando o endereço muda (*pronto no código, teste no celular pendente*), informação ao vivo, botões giratórios e executar um programa já escolhido no computador.
5. Criptografia, iPhone, certificados e publicação.

## Depois

- Pareamento por QR.
- CI do app e testes E2E.
- Ícone do agente na barra de menus/bandeja.

## Fora de escopo atual

Relay na nuvem, transmitir a tela do computador para o celular, mouse remoto e loja de plugins.
