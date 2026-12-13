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
- Perfis locais por nickname, com UUID offline estável e lançamento direto do Minecraft Java sem login Microsoft.
- Preferência de versão Java e memória guardadas em `%APPDATA%\GojoLauncher\settings.json`.
- Consulta do manifesto oficial de versões Java da Mojang.
- Atalhos para as pastas `.minecraft`, `mods`, `resourcepacks` e `saves`.
- Deteção e abertura do Launcher Java oficial e do Minecraft for Windows.
- Ligações para páginas oficiais de Fabric, Forge, Modrinth, CurseForge e Minecraft.

## Limitações atuais

O modo **Perfil Local (Offline)** inicia diretamente o Minecraft Java com um UUID offline derivado do nickname e não pede login Microsoft. Funciona em mundos single-player e servidores configurados para aceitar jogadores offline; servidores premium/autenticados continuam a exigir uma conta Microsoft válida. O lançamento direto instala/verifica os ficheiros da versão e as bibliotecas/assets necessários.


## Versão Android (Minecraft Java)

A versão Android do Gojo está a ser reconstruída sobre o motor de execução Android do [Amethyst](https://github.com/AngelAuraMC/Amethyst-Android), sucessor do PojavLauncher. Este motor inclui JVMs Android, renderização e controlos móveis para executar Minecraft: Java Edition diretamente no telemóvel. O projeto Amethyst é licenciado sob LGPL-3.0; os respetivos créditos e licenças de terceiros devem ser preservados.

A compilação Android com o motor Java é feita pelo workflow **Build Gojo Android Java** em GitHub Actions. Abre o separador Actions, seleciona a compilação mais recente concluída com sucesso e descarrega o artefacto `Gojo-Android-Java`.

Nota: esta integração está em fase de construção e precisa de testes em dispositivos Android reais. O jogo continua a exigir uma conta Microsoft com Minecraft Java comprado. O desempenho e a compatibilidade dependem do processador, GPU, RAM e versão Android do telemóvel.
