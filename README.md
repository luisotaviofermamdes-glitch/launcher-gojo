# Launcher Gojo

**Estado:** protótipo Windows em desenvolvimento; não é ainda um launcher completo independente.

Launcher para Windows em desenvolvimento, com interface própria em Rust/egui.

## Já implementado nesta versão
- Escolha entre Java Edition e Bedrock Edition.
- Abre o launcher Java oficial ou Minecraft for Windows se estiverem instalados e registados no menu Iniciar.
- Perfis locais múltiplos: adicionar, selecionar e apagar nicknames guardados em `%APPDATA%\\GojoLauncher\\settings.json`.
- Preferências guardadas localmente (versão Java escolhida e RAM desejada).
- Escolha de versão preferida e memória desejada guardadas localmente.
- Atalho para a página oficial de download do Minecraft.
- Atalhos para os instaladores oficiais do Fabric e Forge e para as aplicações Modrinth e CurseForge.
- Atalho para a página oficial de download/instalação do Bedrock.

## Ainda não implementado
- Login/autorização Microsoft dentro do Gojo Launcher.
- Instalação/download de versões Java, runtime Java e bibliotecas.
- Iniciar diretamente a versão selecionada e aplicar o limite de RAM.
- Instalação de Forge/Fabric/modpacks.
- Instalação automática do Bedrock (a instalação/licença é gerida pela Microsoft Store/Xbox).
- Deteção de conta/licença e testes de execução em PCs reais.

## Login Microsoft e funcionalidades pendentes
O login Microsoft/Xbox/Minecraft ainda não foi integrado. Para isso, é necessário configurar uma aplicação OAuth Microsoft com o respetivo Client ID e implementar o fluxo de autenticação e validação de propriedade do Minecraft. Não se deve colocar segredos privados no repositório.

Os atalhos Fabric/Forge/Modrinth/CurseForge abrem os sites oficiais; não fazem instalação automática nem gestão de mods dentro do Gojo nesta versão.

## Limites dos perfis locais
O nickname guardado é apenas um perfil local de conveniência. Não é uma conta Microsoft, não autentica o jogador e não permite entrar em servidores que exigem autenticação oficial. Não há bypass de autenticação.

## Compilar no GitHub
1. Abre a aba **Actions**.
2. Escolhe **Build Launcher Gojo (Windows)**.
3. Clica em **Run workflow**.
4. Quando a execução terminar com sucesso, descarrega o artefacto `Launcher-Gojo-Windows-x64`.

O executável só deve ser considerado pronto depois de o workflow terminar com sucesso e o programa ser testado.

## Licenças
Este protótipo usa eframe/egui. Consulta as licenças das dependências antes de distribuir. O código do projeto Horizon mencionado anteriormente não foi integrado nesta aplicação independente.
