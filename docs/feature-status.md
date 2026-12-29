# Features do Control Desk

“Implementada” significa que há código no repositório, não que foi validada em dispositivo real. O estado de teste do agente em cada sistema está no [README do agente](../desktop-agent/README.md#funções-por-sistema).

## Prontas no código

| Feature | O que está implementado | Onde |
|---|---|---|
| Desk remoto | Launchers persistentes por aplicativo, seleção das janelas, foco otimista e vários computadores | App |
| Pareamento | PIN de seis dígitos de uso único, busca na rede e token por aparelho | App e agente |
| Apps e janelas | Abrir, focar e fechar por janela, com título, monitor e estado ativo; apps fixados e instalados com ícones | Agente nos três sistemas |
| Navegador | Abrir endereço, fechar navegador, próxima/anterior aba e seleção pela aba visível | Agente nos três sistemas |
| Áudio | Volume, microfone, mute e dispositivo padrão | Agente nos três sistemas |
| Câmeras | Foco, exposição, balanço de branco e ligar/desligar conforme sistema e driver | [Dispositivos](device-shortcuts.md) |
| Atalhos de teclado e mídia | `POST /input/hotkey` e mensagem `hotkey` | Só agente; falta o botão no app |
| Tempo real | WebSocket com snapshots, eventos, ACK/erro e reconexão; fallback HTTP | App e agente |
| Grade | Reordenar, redimensionar (1×1, 2×1, 2×2, 1×2), favoritos e projetos; ícones em cache | App |
| Configuração do agente | Página local com PIN, permissões, aparelhos conectados e início automático | Agente nos três sistemas |
| Painel dedicado | Activity apta a HOME/launcher e PIN local para abrir configuração | Android |
| Diagnóstico | Kermit e Crashlytics | Android |

## Parcial

- **iOS:** fontes comuns, target e controller existem; faltam projeto Xcode e validação em dispositivo.
- **Distribuição do agente:** instaladores e atualização com um clique existem nos três sistemas; nenhuma versão foi publicada ainda.
- **Testes:** o CI cobre o agente; o app ainda não tem CI nem E2E.

## Não implementadas

- Deck com teclas livres, páginas, pastas, perfis e sequências: ver a [revisão para a 1.0](revisao-1.0.md).
- TLS na LAN e armazenamento protegido do token no celular.
- Pareamento por QR.
- Certificados de assinatura para macOS e Windows.

As próximas entregas estão no [roadmap](roadmap.md) e os módulos na [arquitetura](architecture.md).
