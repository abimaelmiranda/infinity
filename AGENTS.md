# Regras do projeto

Para quem mexe no código, pessoa ou IA. A meta: achar o arquivo certo pelo nome e entendê-lo sem ler o resto. O mapa das
pastas está em [docs/development.pt-BR.md](docs/development.pt-BR.md).

## Organização

- **Um assunto por arquivo.** Um tipo principal com o seu `impl`, e o nome do arquivo diz qual é. Tipos pequenos que só
  existem por causa dele moram junto.
- **Até umas 300 linhas, sem contar os testes.** Passou disso, divida em uma pasta com `mod.rs` e um arquivo por parte,
  como `src/emulators` e `src/shop`.
- **`mod.rs` apresenta a pasta.** O comentário do topo diz o que ela faz, os tipos públicos ficam ali e o detalhe, nos
  arquivos ao lado.
- **O núcleo não conhece a interface.** `src/*` faz o trabalho; `src/ui` mostra. Só `src/ui` usa GPUI.
- **Só `src/system` conhece o sistema operacional.** O arquivo do assunto é o contrato; `src/system/windows` e
  `src/system/linux` o cumprem. Todo contrato responde nos dois, nem que seja para dizer que ainda não há.
- **Estado e desenho são separados.** `src/ui/view` só desenha; quem muda o estado fica fora dela.
- **Visibilidade mínima.** Privado por padrão, `pub(super)` ou `pub(crate)` quando basta, `pub` só para uso de fora.

## Código

- Nomes em inglês; textos da tela, comentários e nomes de teste em português do Brasil.
- Comentário explica o porquê. O que o código já diz não precisa de um.
- Funções curtas, com um nível de detalhe cada. Prefira retornar cedo a aninhar.
- Sem `unwrap()` fora dos testes. `expect()` só para o que não tem como falhar, com o motivo no texto.
- Sem abstração para um uso só. Um `trait` nasce quando existe a segunda implementação.

## Interface

- A quantidade de funções não pode aumentar a carga cognitiva. Reuse menus e seletores existentes, agrupe ações relacionadas em um único painel e reorganize opções quando necessário. Exiba detalhes avançados só quando forem relevantes.

- Todo texto que a pessoa lê passa por `t!("…")`, com os valores por nome: `t!("Baixando {percent}%", percent)`. Em uma
  constante, marque com `later!("…")` e mostre com `translate`. O português é a chave; inglês e espanhol ficam em
  `assets/languages`, e um teste diz o que falta. Texto só para log fica fora.
- O app não fala "eu". Ele diz o que aconteceu e, quando dá, o que fazer: "A pasta do save não foi encontrada. Escolha em
  Opções > Saves", e não "Não sei onde o jogo salva". Frases curtas, sem gíria e sem termo técnico.
- Nada que bloqueie roda na thread da interface: use `Launcher::background` e responda com um `Msg`.
- Diálogos e telas são nossos, nunca componentes do Windows.
- Texto digitado passa por `Launcher::typed`; assim o teclado virtual já funciona no campo novo.
- Tudo funciona só com o controle.

## Cuidados

- Senhas e sessões vão para o cofre (`Storage::save_secret`), nunca em texto puro, na tela ou em log.
- Falhou em uma loja, as outras continuam. Um erro vira um aviso que a pessoa entende.
- Baixar ou instalar um programa pede o aceite da pessoa e confere o SHA-256 quando o projeto publica um.
- Testes não usam a biblioteca nem a Steam de verdade: `INFINITY_HOME` e `INFINITY_STEAM` apontam para outra pasta.

## Antes de entregar

```powershell
cargo fmt
cargo clippy --workspace --all-targets   # sem avisos
cargo test --workspace
```

- Mudou a tela? Confira com `tools/captura.ps1`.
- Mudou como algo funciona? Atualize `docs/guide`. Mudou a organização ou a compilação? `docs/development`.
- O `README.md` é a vitrine: só muda com uma novidade que valha mostrar, um aviso novo ou uma tela que ficou diferente.
- `README` e `docs` existem em inglês (`.md`) e em português (`.pt-BR.md`), cada um com os prints na própria língua.
  Mudou um, mude o outro na mesma hora.
- Commits em português, no formato [Conventional Commits](https://www.conventionalcommits.org/pt-br/).

## Para quem vem de C# ou Java

| Lá | Aqui |
| --- | --- |
| Classe | `struct` com os dados e `impl` com os métodos |
| `interface` | `trait`, como `Store` em `src/store.rs` e `Shop` em `src/shop/mod.rs` |
| Herança | Não existe: um tipo guarda o outro, ou os dois cumprem o mesmo `trait` |
| Classe `partial` | Vários `impl` do mesmo tipo em arquivos diferentes; o `Launcher` é assim |
| Hierarquia fechada de classes | `enum` com dados, tratado com `match` |
| `null` | `Option` |
| Exceção | `Result`, passado adiante com `?` |
| Uma implementação por sistema | `src/system`: funções iguais em cada pasta, escolhida ao compilar |
| Namespace | Módulo: a pasta é o caminho |
