# Launcher Gojo

Launcher de Minecraft para Windows, baseado no launcher do projeto [Horizon](https://github.com/horizon-rust/horizon).

## Estado atual

Este repositório prepara uma compilação Windows do launcher Horizon com o nome **Launcher-Gojo.exe**. O código do Horizon é obtido diretamente do repositório original durante a compilação, respeitando a licença LGPL-3.0-or-later.

- Plataforma de compilação: Windows x64.
- Conta Microsoft: suportada pelo launcher Horizon, para contas que possuem Minecraft: Java Edition.
- Conta offline: ainda não implementada. O Horizon original exige autenticação Microsoft; esta compilação não contorna essa exigência.
- O executável é gerado pelo GitHub Actions e publicado como artefacto.

## Como obter o executável

1. Abra a aba **Actions** deste repositório.
2. Execute **Build Launcher Gojo (Windows)** com **Run workflow**, ou faça um push.
3. Quando terminar, abra a execução e descarregue o artefacto **Launcher-Gojo-Windows-x64**.

## Compilar localmente

Instale Rust (stable) e as ferramentas de compilação C++ do Visual Studio. Depois:

```powershell
git clone https://github.com/horizon-rust/horizon.git
cd horizon
cargo build --release --manifest-path launcher/Cargo.toml
```

O executável original é gerado em `launcher/target/release/horizon-launcher.exe` (o caminho pode variar conforme o workspace).

## Créditos e licença

O motor e o launcher base são do projeto Horizon. Consulte a licença LGPL-3.0-or-later e os avisos de copyright no repositório original. O nome e a identidade visual Launcher Gojo são deste projeto.
