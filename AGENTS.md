# Guia para quem contribui

Vale para pessoas e para IAs. O objetivo é que alguém abra o projeto pela primeira vez, ache o arquivo certo pelo nome e
entenda o que ele faz sem ler o resto.

## Organização

- **Um assunto por arquivo.** Um tipo principal com o seu `impl`, e o nome do arquivo diz qual é. Tipos pequenos que só
  existem por causa dele moram junto.
- **Até umas 300 linhas de código, sem contar os testes.** Passou disso, o arquivo tem mais de um assunto: divida em uma
  pasta com `mod.rs` e um arquivo por parte. `src/emulators` e `src/shop` são o exemplo.
- **`mod.rs` apresenta a pasta**: o comentário do topo diz o que ela faz, os tipos públicos ficam ali e o detalhe, nos
  arquivos ao lado.
- **O núcleo não conhece a interface.** `src/*` faz o trabalho; `src/ui` mostra. Nada em `src` fora de `ui` usa GPUI.
- **Só `src/system` conhece o sistema operacional.** O arquivo do assunto é o contrato, com a lógica que vale em
  qualquer lugar; `src/system/windows` e `src/system/linux` o cumprem. Precisou de algo do Windows? Crie ou
  aumente um contrato, e responda também no Linux, nem que seja que ainda não há.
- **Na interface, estado e desenho são separados.** `src/ui/view` só desenha; quem muda o estado fica fora dela.
- **Visibilidade mínima.** Privado por padrão, `pub(super)` ou `pub(crate)` quando basta, `pub` só para o que é usado
  fora.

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

## Código

- Nomes em inglês; textos da tela, comentários e nomes de teste em português do Brasil.
- Comentário explica o porquê. O que o código já diz não precisa de comentário.
- Todo texto que a pessoa lê passa por `t!("…")`, com os valores por nome: `t!("Baixando {percent}%", percent)`. Em
  uma constante, marque com `later!("…")` e mostre com `translate`. O português é a chave; escreva a tradução em
  `assets/languages`, em inglês e em espanhol. Um teste diz o que falta. Texto só para log ou para quem programa fica fora.
- Funções curtas, com um nível de detalhe cada. Prefira retornar cedo a aninhar.
- Sem `unwrap()` fora dos testes. `expect()` só para o que não tem como falhar, com o motivo no texto.
- Sem abstração para um uso só. Um `trait` nasce quando existe a segunda implementação.
- Nada que bloqueie roda na thread da interface: use `Launcher::background` e responda com um `Msg`.
- O sistema aparece dentro do app: diálogos e telas são nossos, nunca componentes do Windows.
- Texto digitado passa sempre por `Launcher::typed`; assim o teclado virtual funciona sozinho no campo novo.

## Cuidados

- Senhas e sessões vão para o cofre (`Storage::save_secret`), nunca em texto puro, na tela ou em log.
- Falhou em uma loja, as outras continuam. Um erro vira um aviso que a pessoa entende.
- Testes não usam a biblioteca nem a Steam de verdade: `INFINITY_HOME` e `INFINITY_STEAM` apontam para outra pasta.

## Antes de entregar

```powershell
cargo fmt
cargo clippy --all-targets   # sem avisos
cargo test
```

Mudou a tela? Confira com `tools/captura.ps1`. Mudou o que a pessoa vê ou como o projeto se organiza? Atualize o README.
