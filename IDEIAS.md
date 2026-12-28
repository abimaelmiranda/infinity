# Ideias

O que já foi combinado e ainda não começou. Ao terminar um item, tire daqui e descreva no README.

## Mais adiante

- Ajustes para os outros emuladores: falta a lista de cada um em `assets/emulators/ajustes`.
- Contador injetado em Vulkan e OpenGL, em DirectX 9 de 64 bits e em DirectX 8 sem conversor.
- Receita de recompilação para Linux.
- Desinstalar uma recompilação pelo app, com aviso sobre os saves que ficam na pasta.
- Baixar uma versão mais nova do catálogo de recompilações sem esperar a do app.
- Idiomas da comunidade: ler outros arquivos de tradução de uma pasta `idiomas`, ao lado do app.
- Preços na moeda de cada país; hoje a loja mostra só reais.
- Ao trocar de idioma, buscar de novo as descrições e os gêneros que já estavam na biblioteca.
- O painel do Home dentro do jogo, pelo mesmo módulo do contador.
- Saves guardados no registro do Windows e saves dos emuladores.
- Conquistas da Epic.
- Ler as conquistas que o LARP More Better guarda para o GTA VI.
- Botão Home em controles de PlayStation.
- Gêneros da IGN em português: são poucos, e uma tabela resolve.
- Opções de início por jogo: argumentos também nos da Steam, executável e pasta de trabalho.

## Linux

A meta é não precisar de outro launcher ao lado: Steam, Epic, emuladores e jogos de fora em um lugar só.

- Rodar o app em um Linux de verdade e acertar o que aparecer; o README diz o que está escrito e o que falta.
- Achar e fechar a janela do jogo pelo X11, que é onde o Proton as abre. Sem isso não há painel do Home.
- Baixar o UMU pelo app, com a pessoa aceitando, e escolher o Proton por jogo. O Hatband fixa a versão e confere o SHA-256.
- Páginas da web com o WebKitGTK, FPS pelo MangoHud, placas AMD e Intel em `/sys/class/drm`, emuladores em Flatpak ou
  AppImage e o cursor escondido com o controle.
- Preparar o jogo depois de instalar (dependências e registro do prefixo). O Hatband já resolve boa parte disso.
- AppImage pelo Velopack, que monta também a partir do Windows.
- Variáveis de ambiente e prefixo por jogo.

## Antes de publicar

- Criar o repositório e passar o endereço dele a `tools/instalador.ps1`; sem isso o app não acha versões novas.
- Decidir se o instalador leva o Legendary junto (GPL-3.0) ou se o app o baixa quando a pessoa aceitar.
- Assinar os arquivos, ou explicar o aviso do Windows na página do download.
- Escolher a licença do projeto.
- Hospedar uma cópia do modelo de tradução: o servidor em `src/translate/mod.rs` é o do Firefox, que não é para outros
  apps.
- Trocar o e-mail pessoal dos commits.
