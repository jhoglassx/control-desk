# Control Desk

Use o celular como um deck de teclas, no estilo Stream Deck, para controlar o computador pela rede local: apps Android/iOS em Kotlin Multiplatform e agente em Rust para macOS, Windows e Linux/Ubuntu. Cada tecla abre ou fecha programas, ajusta volume e microfone, envia atalhos, digita textos, toca sons, controla o OBS e mais.

**Documentação completa:** **[docs/README.md](docs/README.md)**

## Instalar

**[Guia passo a passo para Mac, Windows e Ubuntu](docs/instalar.md)**. Os downloads funcionam a partir da primeira versão publicada.

## Telas

<img src="docs/screenshots/mobile-pairing.jpg" width="200" alt="Tela de pareamento por PIN no celular">

- **Agente (computador):** mostra o PIN temporário e o estado das permissões em uma página local.
- **Deck (celular):** as teclas que você monta, em páginas, pastas e perfis.
- **Pareamento (celular):** encontra o computador na rede e conecta com o PIN de 6 dígitos. Se o endereço do computador mudar, o app o procura e reconecta sozinho.

O agente está em **alfa**: o que já foi testado em cada sistema está na [tabela de funções](desktop-agent/README.md#funções-por-sistema). O iOS tem framework e fontes Swift, mas ainda exige criar o projeto Xcode.

## Desenvolvimento

Requisitos: **JDK 17 ou mais novo** (o Gradle usa o JDK 25 e o baixa se faltar), Android SDK 35, **Rust** estável para o agente e Xcode para iOS e para o pacote macOS.

```bash
./gradlew :core:domain:jvmTest :core:protocol:jvmTest :core:data:jvmTest :composeApp:testDebugUnitTest
./gradlew :composeApp:assembleDebug
cd desktop-agent && cargo test && cargo run
```

O último comando inicia o agente e abre a configuração em `http://127.0.0.1:8741`. No app, toque em **Conectar computador** e informe o IP do computador, a porta `8741` e o PIN mostrado; no emulador Android use `10.0.2.2`.

## Documentação

- [Índice e comandos](docs/README.md)
- [Arquitetura e estado atual](docs/architecture.md)
- [Features implementadas e próximas](docs/feature-status.md)
- [API e especificação](docs/spec.md)
- [Agente: uso, permissões e segurança](desktop-agent/README.md)
- [Configuração iOS](docs/ios-setup.md)
- [Roadmap](docs/roadmap.md)
