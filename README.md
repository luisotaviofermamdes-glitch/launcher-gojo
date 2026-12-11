# Launcher Gojo

Launcher desktop para Minecraft Java, com identidade visual própria inspirada no tema Gojo.

## Código incluído

- `Cargo.toml`: projeto Rust.
- `src/main.rs`: primeira interface desktop, com campo de perfil local, seletor de versão e botões.
- `.github/workflows/build-windows.yml`: compilação automática para Windows x64.

## Estado do projeto

Esta é a primeira base funcional da interface, ainda em desenvolvimento. **Ainda não instala nem inicia o Minecraft.** Também não tem autenticação Microsoft integrada nem suporte offline completo. O perfil local que aparece na interface é apenas visual nesta etapa.

O projeto Horizon foi indicado como referência para a evolução do launcher: https://github.com/horizon-rust/horizon. O código do Horizon ainda não foi incorporado nesta versão.

## Gerar o executável

1. Abre a aba **Actions**.
2. Escolhe **Build Launcher Gojo (Windows)**.
3. Clica em **Run workflow**.
4. Quando a compilação terminar, descarrega o artefacto **Launcher-Gojo-Windows-x64**.

## Compilar no Windows

Instala o Rust stable e executa na pasta do projeto:

```powershell
cargo build --release
```

O executável será criado em `target/release/launcher-gojo.exe`.

## Licenças e créditos

A interface inicial é código deste repositório. O Horizon é um projeto separado e será integrado apenas respeitando a licença e os avisos de copyright aplicáveis.
