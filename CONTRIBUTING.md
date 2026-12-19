# Contributing · Como contribuir

Issues and pull requests are welcome in English or Portuguese. Relatos de compatibilidade e contribuições são bem-vindos nos dois idiomas.

## Local checks

Follow the [build instructions](README.md#build-from-source). Run these checks before opening a pull request.

```sh
./scripts/check.sh
./scripts/build-release.sh
timeout 60s xvfb-run -a dbus-run-session -- ./scripts/smoke-test.sh
./scripts/package.sh
```

The smoke test needs `xvfb`, `xauth`, `xdotool` and `dbus-x11`. Packaging uses Python 3, dpkg and desktop-file-utils. Runtime needs none of those build tools. Never run the smoke test against a personal desktop session.

Use `--demo` for screenshots. Add tests with synthetic inputs for protocol changes. Keep the EN and PT-BR interfaces, quick guide and documentation in sync. Report security issues [privately](SECURITY.md).

## Maintainer release process

1. Update the package version and lockfile. Write bilingual notes in `docs/releases/vX.Y.Z.md`.
2. Run the checks and merge the reviewed commit into main. Wait for both jobs in CI to pass on that exact commit.
3. Create a tag named `vX.Y.Z` on the verified commit and push it. The workflow checks the tag against Cargo.toml, rebuilds and tests the packages, verifies checksums and publishes the GitHub Release.
4. Download the release and run `sha256sum -c SHA256SUMS` alongside both packages. Do not move a published tag.

## Em português

Siga as [instruções de compilação](README.pt-BR.md#compilação) e execute as verificações acima. Use apenas dados simulados em testes e imagens. Ao alterar a interface, confira a janela, a bandeja e o guia nos dois idiomas. Não anexe capturas da sua rede ou dados de conta.

Para uma versão, atualize o Cargo.toml e o Cargo.lock e escreva as notas bilíngues em `docs/releases/vX.Y.Z.md`. Aguarde a CI do commit da main e envie a tag correspondente. O fluxo recompila, testa e publica os pacotes. Baixe os dois arquivos e confira o SHA256SUMS.

Contributions are made under AGPL-3.0-or-later. Preserve the notices for third-party material.
