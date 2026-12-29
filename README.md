# Control Desk

Painel remoto para controlar o computador pela rede local: apps Android/iOS em Kotlin Multiplatform e agente nativo em Rust para macOS, Windows e Linux/Ubuntu. Permite abrir, focar e fechar apps e janelas, ajustar volume e microfone e controlar câmeras.

**Documentação completa:** **[docs/README.md](docs/README.md)**

## Instalar

**[Guia passo a passo para Mac, Windows e Ubuntu](docs/instalar.md)**. Os downloads funcionam a partir da primeira versão publicada.

## Telas

| Grade no celular | Pareamento |
|:---:|:---:|
| <img src="docs/screenshots/mobile-grid.jpg" width="200" alt="Grade de apps, volume e microfone no celular"> | <img src="docs/screenshots/mobile-pairing.jpg" width="200" alt="Tela de pareamento por PIN no celular"> |

- **Agente (computador):** serviço que mostra o PIN temporário e o estado das permissões em uma página local.
- **Grade (celular):** abre apps e controla volume e microfone pela rede local.
- **Pareamento:** o celular encontra o computador na rede e conecta com o PIN de 6 dígitos.

O agente está em **alfa**: o que já foi testado em cada sistema está na [tabela de funções](desktop-agent/README.md#funções-por-sistema). O iOS tem framework e fontes Swift, mas ainda exige criar o projeto Xcode.

## Desenvolvimento

Requisitos: **JDK 21**, Android SDK 35, **Rust** estável para o agente e Xcode para iOS e para o pacote macOS.

```bash
./gradlew :core:domain:jvmTest :core:protocol:jvmTest :core:data:jvmTest :composeApp:testDebugUnitTest
./gradlew :composeApp:assembleDebug
cd desktop-agent && cargo test && cargo run
```

O último comando inicia o agente e abre a configuração em `http://127.0.0.1:8741`. Pareie o celular com o IP do computador, porta `8741` e o PIN mostrado; no emulador Android use `10.0.2.2`.

## Documentação

- [Índice e comandos](docs/README.md)
- [Arquitetura e estado atual](docs/architecture.md)
- [Features implementadas e próximas](docs/feature-status.md)
- [API e especificação](docs/spec.md)
- [Agente: uso, permissões e segurança](desktop-agent/README.md)
- [Configuração iOS](docs/ios-setup.md)
- [Roadmap](docs/roadmap.md)

O mobile mantém launchers persistentes por aplicativo, com ícones reais, tamanho e ordem salvos por computador. As janelas são instâncias selecionáveis por título e monitor; abrir ou fechar uma janela não substitui o launcher. Favoritos de projeto recebem somente as janelas correspondentes.

Microfone, saída de áudio e câmeras podem ser organizados e redimensionados junto aos apps. **Abrir todos os controles** cria um atalho para o painel com as capacidades de cada dispositivo; veja [atalhos de dispositivos](docs/device-shortcuts.md).
