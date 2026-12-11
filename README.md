<div align="center">

<img src=".github/readme/banner.webp" alt="larpandoLOQ: fork do larp afinado pra notebooks de 4 GB de VRAM, com launcher próprio" width="100%">

<a href="https://github.com/Ryannzadas/larpandoLOQ/releases/latest"><img src="https://img.shields.io/badge/BAIXAR_A_%C3%9ALTIMA_VERS%C3%83O-eb3b52?style=for-the-badge&logo=github&logoColor=white" alt="Baixar a última versão"></a>

<a href="https://github.com/Ryannzadas/larpandoLOQ/releases/latest"><img src="https://img.shields.io/github/v/release/Ryannzadas/larpandoLOQ?label=release&color=eb3b52&style=flat-square" alt="Última release"></a> <a href="https://github.com/Ryannzadas/larpandoLOQ/actions/workflows/rtx2050-build.yml"><img src="https://img.shields.io/github/actions/workflow/status/Ryannzadas/larpandoLOQ/rtx2050-build.yml?branch=rtx2050-4gb&label=build%20larp.exe&style=flat-square" alt="Build do larp.exe"></a> <a href="https://github.com/Ryannzadas/larpandoLOQ/actions/workflows/launcher-build.yml"><img src="https://img.shields.io/github/actions/workflow/status/Ryannzadas/larpandoLOQ/launcher-build.yml?branch=rtx2050-4gb&label=build%20launcher&style=flat-square" alt="Build do launcher"></a> <a href="LICENSE"><img src="https://img.shields.io/badge/licen%C3%A7a-GPL--3.0--or--later-3a3242?style=flat-square" alt="Licença GPL-3.0-or-later"></a>

<img src="https://img.shields.io/badge/Rust-1a1a1a?style=flat-square&logo=rust&logoColor=white" alt="Rust"> <img src="https://img.shields.io/badge/Tauri_2-1a1a1a?style=flat-square&logo=tauri&logoColor=24C8DB" alt="Tauri 2"> <img src="https://img.shields.io/badge/WebView2-1a1a1a?style=flat-square&logo=microsoftedge&logoColor=0078D7" alt="WebView2"> <img src="https://img.shields.io/badge/Direct3D_12-1a1a1a?style=flat-square&logo=windows&logoColor=white" alt="Direct3D 12"> <img src="https://img.shields.io/badge/NVIDIA_DLSS-1a1a1a?style=flat-square&logo=nvidia&logoColor=76B900" alt="NVIDIA DLSS">

</div>

<br>

## 🏁 Na garagem

O **larpandoLOQ** é um fork do [LarpCity (`larp`)](https://github.com/larpcity/larp) acertado peça por peça pra **notebooks com 4 GB de VRAM e 16 GB de RAM**. Foi montado e testado num **Lenovo LOQ** (RTX 2050 4 GB, Core i5-12450H, 16 GB de RAM), mas roda em qualquer PC ou notebook Windows NVIDIA x64 de 4, 6 ou 8 GB ou mais, porque o launcher já traz um perfil pronto pra cada placa.

<p align="center">
  <img src=".github/readme/jogar.webp" alt="Tela Jogar do launcher: fundo de pontos interativo, botão JOGAR e cards com a placa de vídeo, a pasta do jogo, os runtimes e o FPS da última sessão" width="88%">
</p>

> [!IMPORTANT]
> Este repositório e os arquivos das Releases **não trazem arquivos do jogo, código proprietário, saves, caches nem DLLs proprietárias** (`D3D12`, `DLSS`, `FSR`). Você precisa da sua própria cópia do título de Xbox Series e de uma pasta de um `Larp` que já funciona, de onde o launcher importa as bibliotecas em 1 clique.

<br>

## 🔧 Ficha técnica

O que foi mexido no motor pra caber em 4 GB de VRAM sem engasgar:

| Peça | O que faz | Resultado |
|---|---|---|
| **Alocador D3D12MA em 4 pools** | Blocos menores (`16 MiB` fixos e `8 MiB` temporários) e prioridade de residência no WDDM | Menos VRAM desperdiçada em blocos meio vazios |
| **Cópias de shadow na RAM** | Move as cópias `Class::Placeable` pra RAM do sistema (`LARP_LOW_VRAM_COPIES_IN_RAM=1`) | ~700 MB de VRAM dedicada livres |
| **Tetos de cache** | Mip cache em `LARP_KEPT_MIPS_MB=32` e pipelines residentes em `LARP_DRAWN_PIPELINE_LIMIT=1500`, com guarda de VRAM e do commit do Windows | VRAM sob controle em áreas cheias |
| **Reserva de `+128 MiB` pra alocações pequenas** (PR `#4097`) | Garante espaço pra alocações de até `256 KiB` quando o `stream_budget` lota | Celular, galeria, mapa e interações não ficam pretos |
| **Fix do crash `+0x2279daa`** | Empréstimo de emergência durante pausas de prestream com `card_room_mb = 0`, devolvido ao sair da pausa | Fim do deadlock de streaming |
| **Backoff no pager** (`#3746` ajustado) | Espaça as recusas periódicas sem travar a fila | Props e texturas continuam carregando |
| **Modo Sem RT** (`LARP_RT=0`) | Zera a BVH de Ray Tracing, mantém a barreira do `MaterialTilesInitial` e usa iluminação e reflexos stand-in (~1,1 ms) | ~1,2 GB de VRAM livres, com DLSS, Reflex e MVFG 2× |
| **CPU `x86-64-v3` + Fat LTO** | AVX2, FMA e BMI2, reuso de buffers de draw e descompressão rANS BCPack em SIMD | −46% no tempo de bind |
| **Launcher próprio** | Rust + Tauri 2 (WebView2): perfis em 1 clique, diagnóstico do PC, importador e atualizador | Configura tudo sem editar `.ini` |

<br>

## 🛞 Pit stop: instalação

Leva uns 3 minutos. Antes da largada, confira:

- Windows 10 ou 11 de 64 bits, placa **NVIDIA RTX** (4 GB de VRAM ou mais) e driver atualizado.
- [Visual C++ 2015–2022 Redistributable (x64)](https://aka.ms/vs/17/release/vc_redist.x64.exe) instalado.
- **Microsoft Edge WebView2**, que já vem no Windows 10 e 11. Se o launcher não abrir, instale o "WebView2 Runtime" no site da Microsoft.
- A pasta do jogo (com o `game_scarlett_master.exe` e os `.rpf`).
- Uma pasta de um **Larp oficial**, só pra importar as DLLs na volta 3.

### Volta 1 · Baixar e extrair fora do OneDrive

1. Na aba **[Releases](https://github.com/Ryannzadas/larpandoLOQ/releases/latest)**, baixe o **`larpandoLOQ-pack.zip`**.
2. Extraia numa pasta curta **fora do OneDrive**, de preferência no SSD secundário: **`D:\Larp`** (ou `C:\Larp`).
3. Evite a Área de Trabalho e os Documentos se o OneDrive sincroniza essas pastas: ele trava o cache de ~90 mil shaders.

### Volta 2 · Vincular a pasta do jogo

<img src=".github/readme/setup.webp" alt="Aba Setup do PC: diagnóstico do sistema em grade e o campo da pasta do jogo com o selo Vinculada" width="100%">

1. Abra o **`larpandoLOQ-launcher.exe`** e clique em **Setup do PC** no menu.
2. O **diagnóstico** confere sozinho a placa, a RAM, o disco, o OneDrive, o overlay da NVIDIA, o plano de energia, o shader heap e os runtimes. O que estiver amarelo tem dica do lado.
3. Em **Pasta do jogo**, clique em **Procurar…** e escolha a pasta do `game_scarlett_master.exe`. O selo fica verde: **Vinculada**.

### Volta 3 · Importar as DLLs e otimizar o Windows

<img src=".github/readme/setup-dlls.webp" alt="Bibliotecas de runtime com o botão Importar de outra pasta e a grade de otimizações do Windows" width="100%">

1. Em **Bibliotecas de runtime**, marque **Trazer saves e storage juntos** se quiser trazer seu progresso.
2. Clique em **Importar de outra pasta…** e escolha a pasta principal (ou a `bin\`) do seu Larp. O launcher copia `D3D12\`, `dlss\`, `fsr\` e as DLLs MSVC pra `bin\`, e o selo fica **Instaladas**.
3. Nas **Otimizações do Windows**, clique em:
   - **NVIDIA Shader Heap 1024 MiB** (aceite o pedido de admin): evita o crash `0x887A0005` (Device Lost).
   - **Exclusão no Defender** (aceite o pedido de admin): o antivírus para de escanear os blobs de shader a cada boot.
   - **Memória virtual**, se o PC tem 16 GB de RAM. O passo a passo está logo abaixo.

<details>
<summary><b>Como configurar a memória virtual (pagefile) com 16 GB de RAM</b></summary>

1. Na janela que abrir, vá em **Avançado** → **Desempenho (Configurações)** → **Avançado** → **Memória virtual (Alterar…)**.
2. Desmarque **Gerenciar automaticamente…**.
3. No SSD com mais espaço (ex.: `D:`), escolha **Tamanho personalizado**:
   - **Tamanho inicial:** `16384` MB
   - **Tamanho máximo:** `32768` MB
4. Clique em **Definir** → **OK** e reinicie o Windows.

</details>

<details>
<summary><b>Notebook com GPU integrada + NVIDIA (ex.: Lenovo LOQ)</b></summary>

Abra **Configurações do Windows → Sistema → Tela → Elementos gráficos**, adicione `D:\Larp\bin\larp.exe` e marque **Alto desempenho (NVIDIA RTX …)**.

</details>

### Volta 4 · Escolher o perfil da sua placa

<img src=".github/readme/perfis.webp" alt="Aba Perfis: quatro cards coloridos numerados de 01 a 04, com o selo Ideal p/ seu PC no perfil LOQ 4 GB Turbo" width="100%">

Abra **Perfis** e clique em **Aplicar perfil** no card da sua placa. O selo branco **Ideal p/ seu PC** já marca o certo pela VRAM detectada.

| # | Perfil | Placas | Acerto |
|:-:|---|---|---|
| 01 | **LOQ 4 GB Turbo (Sem RT)** ⭐ | RTX 2050 / 3050 4 GB | Series S · **Sem RT** · 720p DLSS Performance · MVFG 2× · texturas −2 níveis · stream `3200 MB` · draw calls otimizados |
| 02 | **LOQ 4 GB (Com RT)** | RTX 2050 / 3050 4 GB (quem quer RT) | Series S · RT ligado · 720p DLSS Performance · MVFG 2× · cópias na RAM · stream `2600 MB` |
| 03 | **Notebook 6 GB** | RTX 3050 6 GB / RTX 4050 | Series S · RT ligado · 1080p DLSS Balanced · MVFG 2× · texturas −1 nível · stream `3000 MB` |
| 04 | **PC / Note 8 GB+** | RTX 3060 / 4060 / 3070+ | Series X · RT ligado · 1080p DLSS Quality · texturas completas · stream automático |

### Volta 5 · Ajuste fino e largada

<img src=".github/readme/jogar-config.webp" alt="Configurações rápidas da tela Jogar: console, resolução, upscaler, frame generation, limite de FPS, stream budget e o modo Sem RT" width="100%">

Tudo na tela **Jogar** salva sozinho assim que você clica:

- **Perfil do console:** `Series S` (use `Series X` só com 8 GB de VRAM ou mais).
- **Resolução:** `1280 × 720 (720p)` em 4 GB, pra VRAM ficar abaixo do limite e o FPS alto.
- **Upscaler:** `DLSS` + `Performance` (ou `Balanced`, se sobrar GPU).
- **Frame Generation:** `2×` + **`MVFG`**. O MVFG usa só **8 MB de VRAM**, contra ~62 MB do FSR FG.
- **Limite de FPS:** `60`.
- **Stream budget:** `3200 MB` é o padrão pra 4 GB (zero recusas). Use `2700 MB` pra segurar um pouco mais de VRAM e `2200 MB` só no aperto.
- **Modo Sem RT:** deixe **ligado** em placas de 4 GB.

Depois é só clicar em **JOGAR**. Na primeira vez (ou ao alternar entre Sem RT e RT ligado), o jogo compila o cache de shaders: **espere a barra no topo chegar em 100%**. Teclado, mouse e controle ficam pausados de propósito até terminar. Da segunda vez em diante, ele entra em uns **20 segundos**.

<br>

## 🎛️ Ajustes de box (Avançado)

<img src=".github/readme/avancado.webp" alt="Aba Avançado com chaves do motor 4 GB e sliders de stream budget, pipelines, threads de compilação e mips" width="100%">

Pra quem quer mexer no motor: redução de draw calls, cópias de shadow na RAM, float rápido NVIDIA e sliders de stream budget, limite de pipelines, threads de compilação do cache, mips na VRAM, reserva mínima de RAM e espera por pipeline. Cada ajuste mostra a variável `LARP_*` que ele grava.

<br>

## 🕹️ Painel do piloto

| Tecla | Função |
|---|---|
| **`F9`** | Liga e desliga o overlay de desempenho (FPS, frametime, VRAM) |
| **`F10`** | Menu de configurações ao vivo (resolução, DLSS, MVFG, texturas, controles) |
| **`F7`** | Alterna a visão em primeira pessoa |
| **`F8`** | Alterna a centralização da câmera no veículo (`auto` / `off` / `on`) |
| **`Alt + Enter`** | Alterna entre janela e tela cheia sem bordas |

**Dicas de pista pro Lenovo LOQ e notebooks de 4 GB:**

- **Na tomada, em Modo Desempenho:** aperte **`Fn + Q`** até o LED do botão power ficar **vermelho**. Use um suporte elevado pra ventilar.
- **Desligue o NVIDIA Overlay** (NVIDIA App → Configurações → Sobreposição): libera ~400 MB de VRAM na hora.
- **Pause o Wallpaper Engine** e feche abas pesadas e o Discord com aceleração de hardware. Em 4 GB, cada 300 a 500 MB livres aparecem no FPS.

<br>

## 🔁 Revisão: como atualizar

<img src=".github/readme/console.webp" alt="Aba Console: versão instalada ao lado da versão no GitHub, novidades da release e botão de atualizar" width="100%">

O launcher confere o GitHub sozinho ao abrir. Quando sair versão nova:

1. Aparece o aviso **Nova versão disponível** (e o selo **Novo** no menu **Console**).
2. Clique em **Atualizar e reiniciar**.
3. Ele baixa o pacote, troca `bin\larp.exe`, `bin\shader-replace\`, `BUILD.txt` e o próprio launcher, reinicia e mostra o que mudou.

**Saves, cache de shaders e configurações continuam intactos.**

<br>

## 🧰 Oficina: compilar do código-fonte

O GitHub Actions compila tudo em [`rtx2050-build.yml`](.github/workflows/rtx2050-build.yml) (motor `larp.exe` com `x86-64-v3`, Fat LTO, testes e pacote) e em [`launcher-build.yml`](.github/workflows/launcher-build.yml) (só o launcher, rápido).

<details>
<summary><b>Compilar no seu PC</b></summary>

Precisa de: Rust stable, Visual Studio com **Desenvolvimento para desktop com C++** (MSVC x64 + Windows SDK) e o WebView2. Rode no **PowerShell** (no Git Bash, o `link` do MSYS atrapalha o linker do MSVC).

1. Compile o motor:

   ```powershell
   $env:RUSTFLAGS = "-C target-cpu=x86-64-v3"
   cargo build --release -p larp
   ```

2. Compile o launcher (Tauri; a interface em `launcher/ui/` vai embutida no `.exe` e o ícone é gerado no `build.rs`):

   ```powershell
   cargo build --manifest-path launcher/Cargo.toml --release
   ```

3. Rode os testes do launcher:

   ```powershell
   cargo test --manifest-path launcher/Cargo.toml
   ```

</details>

<details>
<summary><b>Planta do launcher</b></summary>

```text
launcher/
├── Cargo.toml            Tauri 2, ureq, zip, rfd
├── build.rs              gera o ícone .ico em tempo de build (sem binário no git)
├── tauri.conf.json       janela sem borda, CSP e pasta da interface
├── capabilities/         permissões da janela (eventos, minimizar, arrastar)
├── src/
│   ├── main.rs           ponto de entrada
│   ├── app.rs            comandos e eventos entre a interface e o Rust
│   ├── config.rs         options.ini, user.env, settings.ini e launcher.json
│   ├── hardware.rs       diagnóstico (nvidia-smi, energia, OneDrive, play.log)
│   ├── profiles.rs       os 4 perfis em 1 clique
│   ├── runner.rs         abre o jogo, importa DLLs, ações de admin
│   └── updater.rs        GitHub Releases, download e troca do próprio .exe
└── ui/
    ├── index.html        estrutura da janela
    ├── style.css         tema carmesim, cards e animações
    ├── app.js            telas, fundo de pontos e chamadas ao Rust
    └── fonts/            Chakra Petch e Inter Tight (OFL)
```

</details>

<br>

## 🏆 Equipe e licença

O **larpandoLOQ** é um fork comunitário feito sobre:

- **[LarpCity (`larp`)](https://github.com/larpcity/larp)** (`GPL-3.0-or-later`), com todos os seus contribuidores e mantenedores.
- **CNF (`larp` commit `1c2a608`)**, **[VIctory](https://github.com/Marvisak/VIctory)** (Marvisak e contribuidores, incluindo os stand-ins Sem RT inspirados no fork GTX 1660 / beloooo), **[Darner](https://github.com/tyr0nsur/Darner)** e **[XCL](https://github.com/ivall/xcl)**.

Distribuído sob a licença **GPL-3.0-or-later**. Veja [LICENSE](LICENSE).

<br>

<div align="center">
  <a href="https://hydra-labs-studio.vercel.app">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset=".github/readme/desenvolvido-por-hydra-labs-escuro.svg">
      <source media="(prefers-color-scheme: light)" srcset=".github/readme/desenvolvido-por-hydra-labs-claro.svg">
      <img src=".github/readme/desenvolvido-por-hydra-labs-escuro.svg" alt="Desenvolvido por Hydra Labs" width="196" height="28">
    </picture>
  </a>
</div>
