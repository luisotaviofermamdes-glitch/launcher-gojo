# Launcher Gojo

Launcher de Minecraft para Windows, escrito em Rust com egui.

## Compilar no Windows

1. Instala o Rust estável: https://www.rust-lang.org/tools/install
2. Abre PowerShell na pasta do projeto.
3. Executa:

```powershell
cargo build --release
```

O executável será criado em `target\release\launcher-gojo.exe`.

## Dependências do Windows

Se o Windows indicar que falta `VCRUNTIME140.dll` ou outra DLL do runtime Visual C++, instala o pacote oficial:
https://aka.ms/vc14/vc_redist.x64.exe

Verifica a instalação com:

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\check-vc-runtime.ps1
```

Não descarregues DLLs individuais de sites de terceiros.

## Funcionalidades atualmente implementadas

- Interface própria com seleção Java / Bedrock.
- Perfis locais por nickname (não são contas Microsoft).
- Preferência de versão Java e memória guardadas em `%APPDATA%\GojoLauncher\settings.json`.
- Consulta do manifesto oficial de versões Java da Mojang.
- Atalhos para as pastas `.minecraft`, `mods`, `resourcepacks` e `saves`.
- Deteção e abertura do Launcher Java oficial e do Minecraft for Windows.
- Ligações para páginas oficiais de Fabric, Forge, Modrinth, CurseForge e Minecraft.

## Limitações atuais

Este projeto ainda não implementa autenticação Microsoft, instalação autónoma de versões Java, download de bibliotecas/assets nem lançamento direto de uma versão Java. O botão **Jogar** abre a aplicação oficial instalada. Um nickname local não substitui uma conta Microsoft válida.


## Versão Android (em desenvolvimento)

O projeto Android fica em `android/` e usa Kotlin + Jetpack Compose. Para compilar localmente, instala Android Studio e executa:

```bash
cd android
gradle :app:assembleDebug
```

O APK de pré-visualização permite abrir o PojavLauncher (para Minecraft Java, se estiver instalado) e Minecraft Bedrock (se estiver instalado), além de abrir o catálogo Modrinth no navegador. A integração nativa para instalar versões, loaders e iniciar Java sem uma aplicação externa ainda não está implementada.
