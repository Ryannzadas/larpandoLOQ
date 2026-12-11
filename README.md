# larpandoLOQ

[![Build RTX 2050 4GB](https://github.com/Ryannzadas/larpandoLOQ/actions/workflows/rtx2050-build.yml/badge.svg?branch=rtx2050-4gb)](https://github.com/Ryannzadas/larpandoLOQ/actions/workflows/rtx2050-build.yml)
[![Launcher Fast Build](https://github.com/Ryannzadas/larpandoLOQ/actions/workflows/launcher-build.yml/badge.svg?branch=rtx2050-4gb)](https://github.com/Ryannzadas/larpandoLOQ/actions/workflows/launcher-build.yml)
[![Latest Release](https://img.shields.io/github/v/release/Ryannzadas/larpandoLOQ?label=release)](https://github.com/Ryannzadas/larpandoLOQ/releases/latest)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-crimson.svg)](LICENSE)

Fork otimizado do [LarpCity (`larp`)](https://github.com/larpcity/larp) pensado especialmente para **notebooks com 4 GB de VRAM e 16 GB de RAM** — desenvolvido e testado em um **Lenovo LOQ (RTX 2050 4 GB + Core i5-12450H + 16 GB RAM)**, mas compatível com qualquer PC/notebook Windows NVIDIA x64 (4 GB, 6 GB ou 8 GB+) graças ao **Launcher nativo com perfis em 1 clique**.

> **Aviso importante:** este repositório e seus arquivos de Release **não contêm arquivos do jogo, código proprietário, saves, caches nem DLLs proprietárias** (`D3D12`, `DLSS`, `FSR`). Você precisa ter sua própria cópia do título de Xbox Series e importar as bibliotecas de runtime de uma pasta `Larp` existente (o próprio launcher faz isso em 1 clique).

---

## O que o larpandoLOQ melhora em placas de 4 GB VRAM

- **Pacote de Sobrevivência 4 GB VRAM:**
  - Alocador D3D12MA segregado em 4 pools com blocos reduzidos (`16 MiB` permanentes / `8 MiB` transientes) e prioridades de residência WDDM.
  - Cópias shadow (`Class::Placeable`) movidas para **RAM L0 do sistema** (`LARP_LOW_VRAM_COPIES_IN_RAM=1`), poupando ~700 MB de VRAM dedicada.
  - Teto de mip cache (`LARP_KEPT_MIPS_MB=32`), limite de pipelines residentes (`LARP_DRAWN_PIPELINE_LIMIT=1500`) com guarda de VRAM e commit do Windows.
  - **Reserva protegida de `+128 MiB` para alocações pequenas (`<= 256 KiB`, PR `#4097`):** impede que texturas/geometria grandes bloqueiem a tela do celular, galeria, mapa e interações quando o `stream_budget` lota.
  - **Fix do crash `+0x2279daa` (deadlock de streaming):** empréstimo temporário de emergência durante pausas de prestream quando `card_room_mb = 0`, devolvido automaticamente ao sair da pausa.
  - **Backoff periódico no pager (`#3746` ajustado):** reduz tempestades de recusas sem travar a fila de streaming (interações, props e texturas continuam responsivos).
- **Modo Sem RT (`LARP_RT=0`, Stand-In 4 GB):**
  - Zera a VRAM de BVH/Ray Tracing (~1,2 GB livres), mantém barreira UAV do `MaterialTilesInitial` (evitando flicker nas bordas sem apagar telas emissivas de TV/celular) e usa stand-ins leves de iluminação indireta e reflexos (~1,1 ms), **mantendo DLSS + NVIDIA Reflex + MVFG 2x** com cache de shaders isolado.
- **Pacote Turbo de CPU (`x86-64-v3` AVX2/FMA/BMI2 + Fat LTO):**
  - Reuso de buffers de draw (`-46%` tempo de bind) e descompressão rANS BCPack com **AVX2 SIMD**.
- **Launcher nativo (`larpandoLOQ-launcher.exe`):**
  - Interface obsidian leve em Rust (`egui`), **Configurações Rápidas** com salvamento automático direto na tela inicial, **4 perfis em 1 clique**, diagnóstico de Windows/GPU, importador de DLLs/saves e atualizador direto do GitHub.

---

## Passo a Passo: Instalação (Primeira Vez)

Siga esta ordem — leva menos de 3 minutos:

### 1. Pré-requisitos no Windows
- Windows 10 ou Windows 11 64-bit com placa **NVIDIA RTX** (4 GB+ VRAM) e driver atualizado.
- [Visual C++ 2015–2022 Redistributable (x64)](https://aka.ms/vs/17/release/vc_redist.x64.exe) instalado.
- Sua pasta do jogo (contendo `game_scarlett_master.exe` e os arquivos `.rpf`).
- Uma pasta de um **Larp oficial** já baixado (somente para importar as DLLs `D3D12\`, `dlss\` e `fsr\` no passo 4).

### 2. Baixar e Extrair (FORA do OneDrive!)
1. Acesse a aba **[Releases](https://github.com/Ryannzadas/larpandoLOQ/releases/latest)** aqui no GitHub e baixe o arquivo **`larpandoLOQ-pack.zip`**.
2. Extraia o `.zip` para uma pasta curta **fora do OneDrive** — de preferência no SSD secundário ou raiz do disco:
   - Recomendado: **`D:\Larp`** (ou `C:\Larp`).
   - **Evite** colocar na Área de Trabalho/Documentos se o OneDrive sincronizar essas pastas (causa travamentos no cache de ~90 mil shaders).

### 3. Vincular a Pasta do Jogo
1. Abra o **`larpandoLOQ-launcher.exe`** dentro da pasta que você extraiu.
2. Clique em **`Setup do PC`** no menu lateral esquerdo.
3. Em **PASTA DO JOGO**, clique em **`Procurar...`** e selecione a pasta onde está o `game_scarlett_master.exe`.
4. O selo ao lado vai ficar verde (**`VINCULADA`**).

### 4. Importar as DLLs de Runtime (e Saves, se quiser)
1. Ainda na aba **`Setup do PC`**, no bloco **BIBLIOTECAS DE RUNTIME (D3D12, DLSS, FSR)**:
2. Marque **`Importar saves e storage juntos`** se quiser trazer seu progresso de outra instalação do Larp.
3. Clique em **`Importar DLLs de outra pasta...`** e selecione a pasta principal (ou a pasta `bin\`) do seu Larp existente.
4. O launcher copia automaticamente `D3D12\`, `dlss\`, `fsr\` e as DLLs MSVC para `bin\`. O selo fica verde (**`INSTALADAS`**).

### 5. Otimizações do Windows em 1 Clique (MUITO IMPORTANTE!)
Ainda na aba **`Setup do PC`**, no bloco **OTIMIZAÇÕES DO WINDOWS & ATALHOS**:

1. Clique em **`NVIDIA Shader Heap 1024 MiB (Admin)`** e aceite o UAC.
   - *Evita o crash `0x887A0005` (Device Lost) em placas NVIDIA.*
2. Clique em **`Exclusão Defender p/ cache\ (Admin)`** e aceite o UAC.
   - *Evita o Windows Defender escanear dezenas de milhares de blobs de shader a cada boot.*
3. **Se o seu PC/notebook tem 16 GB de RAM:** clique em **`Memória Virtual (Pagefile)`**:
   - Vá na aba **Avançado** → **Desempenho (Configurações)** → **Avançado** → **Memória virtual (Alterar...)**.
   - Desmarque *"Gerenciar automaticamente..."*.
   - No SSD com mais espaço (ex.: `D:`), selecione **Tamanho personalizado**:
     - **Tamanho inicial:** `16384` MB
     - **Tamanho máximo:** `32768` MB
   - Clique em **Definir** → **OK** e reinicie o Windows.
4. **Se o notebook tem GPU integrada + NVIDIA dedicada (ex.: Lenovo LOQ):**
   - Abra **Configurações do Windows → Sistema → Tela → Elementos gráficos**.
   - Adicione `D:\Larp\bin\larp.exe` e marque **Alto desempenho (NVIDIA RTX ...)**.

---

## Passo a Passo: Configuração Ideal

### 1. Escolher o Perfil em 1 Clique
No launcher, abra a aba **`Perfis`** e clique em **`Aplicar este perfil`** no card da sua placa:

| Perfil | Placas Indicadas | Principais Ajustes |
|---|---|---|
| **LOQ 4 GB Turbo (Sem RT)** ⭐ | **RTX 2050 / 3050 4 GB** (Lenovo LOQ, Nitro, etc.) | Series S · **Sem RT** (`LARP_RT=0`) · 720p DLSS Performance · MVFG 2x · Texturas `-2 níveis` · Stream `2700 MB` · Draw calls otimizados |
| **LOQ 4 GB (Com RT)** | RTX 2050 / 3050 4 GB (quem quer manter RT ligado) | Series S · RT ON · 720p DLSS Performance · MVFG 2x · Cópias em RAM L0 · Stream `2600 MB` |
| **Notebook 6 GB** | RTX 3050 6 GB / RTX 4050 6 GB | Series S · RT ON · 1080p DLSS Balanced · MVFG 2x · Texturas `-1 nível` · Stream `3000 MB` |
| **PC / Note 8 GB+** | RTX 3060 / 4060 / 3070+ | Series X · RT ON · 1080p DLSS Quality · Texturas Full · Stream `Auto` |

### 2. Ajustes Rápidos na Tela Inicial (`Jogar`)
Todas as opções na tela **`Jogar`** salvam automaticamente assim que você clica:

- **Perfil do Console:** `Series S` (use `Series X` apenas em 8 GB+ VRAM).
- **Resolução:** `1280 × 720 (720p)` em 4 GB VRAM para manter VRAM abaixo de 4 GB e FPS alto.
- **Upscaler:** `DLSS` + `Performance` (ou `Balanced` se quiser mais nitidez sobrando GPU).
- **Frame Generation:** `2x` + **`MVFG`** (o MVFG usa apenas **8 MB de VRAM**, contra ~62 MB do FSR FG — perfeito pra 4 GB!).
- **Limite de FPS:** `60`.
- **Stream Budget:**
  - **`2700 MB`** *(padrão recomendado para 4 GB)* — equilíbrio entre FPS alto, pouca VRAM extra e zero travamentos em scripts/interações.
  - **`3200 MB`** — se notar qualquer textura/prop demorando a carregar em áreas densas (usa um pouco mais de VRAM).
  - **`2200 MB`** — apenas se precisar segurar a VRAM no mínimo absoluto.
- **Modo Sem RT (Stand-In 4 GB):** deixe **ligado (`Sem RT`)** em placas de 4 GB para máximo FPS e estabilidade.

### 3. Primeira Inicialização (Compilação de Pipelines)
1. Clique no botão **`▶ Jogar`** no canto inferior direito do launcher.
2. **Na primeira vez** (ou ao alternar entre `Sem RT` e `RT ON`), o jogo vai compilar o cache de shaders/pipelines — **espere a barra no topo da tela chegar em 100%** (teclado, mouse e controle ficam pausados de propósito até terminar).
3. **Da segunda vez em diante**, o jogo entra direto em cerca de **20 segundos**!

---

## Dicas Extras para Lenovo LOQ / Notebooks 4 GB

- **Jogue na tomada em Modo Desempenho:** no Lenovo LOQ, aperte **`Fn + Q`** até o LED do botão power ficar **vermelho** (libera o limite de energia da RTX 2050 e da CPU). Use suporte elevado para boa ventilação.
- **Desative o NVIDIA Overlay** (no NVIDIA App → Configurações → Sobreposição NVIDIA): libera **~400 MB de VRAM** na hora!
- **Pause o Wallpaper Engine** e feche abas pesadas do navegador / Discord acelerado por hardware antes de jogar — em placa de 4 GB, cada 300–500 MB livres de VRAM fazem diferença direta no FPS e nos engasgos.

---

## Atalhos Úteis Dentro do Jogo

| Tecla | Função |
|---|---|
| **`F9`** | Liga/desliga o overlay de desempenho (FPS, frametime, VRAM) |
| **`F10`** | Abre o menu de configurações ao vivo (resolução, DLSS, MVFG, texturas, controles) |
| **`F7`** | Alterna visão em primeira pessoa |
| **`F8`** | Alterna auto-centralização da câmera no veículo (`auto` / `off` / `on`) |
| **`Alt + Enter`** | Alterna janela / tela cheia sem bordas |

---

## Como Atualizar o larpandoLOQ

Quando sair uma versão nova:
1. Abra o `larpandoLOQ-launcher.exe`.
2. Vá em **`Console`** (ou clique em **`Updates`** no canto inferior esquerdo).
3. Clique em **`Verificar nova versão`** → **`Instalar`**.

O atualizador baixa o `.zip` da Release mais recente no GitHub e atualiza **somente** `bin\larp.exe`, `bin\shader-replace\` e `BUILD.txt` — seus **saves, cache de shaders e configurações continuam intactos**.

---

## Compilar do Código-Fonte

O projeto é compilado automaticamente via GitHub Actions em [`.github/workflows/rtx2050-build.yml`](.github/workflows/rtx2050-build.yml) (motor `larp.exe` com `-C target-cpu=x86-64-v3`, Fat LTO + testes + pacote) e [`.github/workflows/launcher-build.yml`](.github/workflows/launcher-build.yml) (build rápido só do launcher).

Para compilar localmente no Windows (Rust stable + Visual Studio C++ x64 Build Tools + Windows SDK):

```powershell
# Compilar o motor larp.exe (x86-64-v3)
$env:RUSTFLAGS = "-C target-cpu=x86-64-v3"
cargo build --release -p larp

# Compilar o launcher nativo (com ícone LOQ embutido via build.rs)
cargo build --manifest-path launcher/Cargo.toml --release
```

---

## Créditos e Licença

O **larpandoLOQ** é um fork comunitário baseado em:

- **[LarpCity (`larp`)](https://github.com/larpcity/larp)** (`GPL-3.0-or-later`) e todos os seus contribuidores e mantenedores.
- **CNF (`larp` commit `1c2a608`)**, **[VIctory](https://github.com/Marvisak/VIctory)** (Marvisak e contribuidores, incluindo os stand-ins No-RT originalmente inspirados no fork GTX 1660 / beloooo), **[Darner](https://github.com/tyr0nsur/Darner)** e **[XCL](https://github.com/ivall/xcl)**.

Distribuído sob a licença **GPL-3.0-or-later**. Veja [LICENSE](LICENSE).
