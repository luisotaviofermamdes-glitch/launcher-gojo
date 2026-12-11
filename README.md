# Launcher Gojo

Projeto de launcher para Windows baseado no código do launcher do [Horizon](https://github.com/horizon-rust/horizon).

## O que está no repositório

- `src/main.rs` e `Cargo.toml`: protótipo independente da interface Gojo.
- `.github/workflows/build-windows.yml`: descarrega o código-fonte do Horizon e tenta compilar o launcher original para Windows, publicando o executável como artefacto.

## Importante: o que este launcher inicia

O Horizon é um jogo/engine próprio, não é um launcher vanilla do Minecraft Java. O launcher original prepara versões Horizon. Esta compilação usa o launcher original como base; não o transforma automaticamente num launcher para todas as versões Minecraft.

O launcher Horizon utiliza autenticação Microsoft e requer uma conta que possua Minecraft Java Edition para os recursos que dependem dessa licença. O código original não oferece nomes offline. Não existe bypass de autenticação nesta versão.

## Compilar

1. Abra **Actions**.
2. Escolha **Build Launcher Gojo (Windows)**.
3. Clique em **Run workflow**.
4. Se a compilação passar, descarregue **Launcher-Gojo-Windows-x64** nos artefactos da execução.

## Estado

A interface Gojo ainda é um protótipo separado. A integração da identidade visual, nome, ícone e eventuais ajustes no launcher Horizon ainda precisa de ser feita e testada. O executável só deve ser considerado pronto depois de uma execução bem-sucedida do workflow.

## Licenças

O launcher Horizon é licenciado sob LGPL-3.0-or-later. Consulte o repositório original e preserve os avisos de copyright e os termos da licença ao distribuir versões modificadas.
