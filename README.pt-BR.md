<div align="center">

<img src="docs/images/icon.png" alt="" width="96">

# ttlcd

**Um substituto leve do “TT LCD Screen” da Thermaltake, para Windows e Linux.**

[![versão](https://img.shields.io/github/v/release/madebybit/ttlcd?label=versão&color=29d3ff)](https://github.com/madebybit/ttlcd/releases/latest)
[![plataforma](https://img.shields.io/badge/plataforma-Windows%20%7C%20Linux-9d6bff)](#download)
[![Rust](https://img.shields.io/badge/Rust-2b2f3a?logo=rust)](#compilar)
[![licença](https://img.shields.io/github/license/madebybit/ttlcd?label=licença&color=2b2f3a)](LICENSE)

[English](README.md) · **Português**

<a href="#download">Download</a> · <a href="#o-que-faz">O que faz</a> · <a href="#minecube-360">MineCube 360</a> · <a href="#linha-de-comando">Linha de comando</a> · <a href="#compilar">Compilar</a> · <a href="#créditos">Créditos</a>

<img src="docs/images/editor.pt-BR.png" alt="O editor do ttlcd com o painel Cubo" width="860">

<sub>O editor com um MineCube 360, com um tema em cada face. As imagens desta página usam um cubo simulado e leituras de exemplo.</sub>

</div>

O ttlcd é um editor e transmissor para o LCD dos water coolers da Thermaltake, escrito em Rust. Monte uma tela com relógio, sensores, imagens e vídeos, e ela vai para o painel exatamente como você vê. Funciona com o **TH360 V3 Ultra** e com o [**MineCube 360 Ultra ARGB**](#minecube-360), de quatro faces.

O programa é um arquivo só, com ~28 MB no Linux, sem runtime para instalar. O protocolo USB foi obtido por engenharia reversa do app oficial e está documentado em [docs/PROTOCOL.pt-BR.md](docs/PROTOCOL.pt-BR.md).

> [!IMPORTANT]
> **Testado apenas com o Thermaltake TH360 V3 Ultra** (LCD na bomba, USB `264a:2348`, 720×720, firmware V1.0.6) e com o **Thermaltake MineCube 360 Ultra ARGB** (quatro faces de LCD, USB `264a:22c5`, 720×720 cada, firmware V1.0.10). O MineCube só foi testado no Windows.
> Outros water coolers e painéis da Thermaltake suportados pelo TT LCD Screen podem usar o mesmo protocolo, mas **não foram testados**. Use por sua conta e risco; relatos de resultado são bem-vindos nas Issues.

## Por que usar

|                          | TT LCD Screen (oficial) | ttlcd |
|--------------------------|-------------------------|-------|
| Instalação               | ~480 MB (Electron, ffmpeg, OpenCV…) | programa de ~28 MB no Linux (+ ffmpeg e LibreHardwareMonitor no pacote) |
| RAM (transmitindo)       | centenas de MB          | ~47 MB em serviço, ~180 MB com o editor aberto (Linux) |
| Linux                    | não                     | sim |
| Vídeo no painel          | sim                     | sim, 60 fps estáveis, qualidade adaptativa |

## Por dentro

<p align="center"><img src="docs/images/sensors.png" alt="O tema Sensores, com a lista de sensores à direita" width="860"></p>

<p align="center"><sub>Clique em um sensor para colocar na tela. A interface também está em português.</sub></p>

<p align="center"><img src="docs/images/colors.png" alt="O editor em violeta, claro e laranja" width="860"></p>

<p align="center"><sub>A janela vem com oito conjuntos de cores, e você pode escolher as suas.</sub></p>

<p align="center"><img src="docs/images/appearance.pt-BR.png" alt="A página Aparência das configurações" width="640"></p>

## Temas incluídos

<p align="center"><img src="docs/images/themes.png" alt="Os temas Relógio, Sensores e Mínimo" width="860"></p>

<p align="center"><sub>Relógio, Sensores e Mínimo, desenhados pelo próprio ttlcd com leituras de exemplo. Edite um deles ou comece do zero.</sub></p>

## Download

Baixe em **[Releases](https://github.com/madebybit/ttlcd/releases/latest)**. Os pacotes já trazem tudo o que é preciso, sem nenhum download extra.

O suporte ao MineCube começa na versão 0.14.0. O editor novo e os vídeos do TH360 começam na versão 0.15.0.

| Pacote | Conteúdo |
|---|---|
| `ttlcd-…-windows-x64-setup.exe` | **Instalador do Windows**: os mesmos arquivos do zip, atalho no menu Iniciar, opção de iniciar com o Windows e desinstalador |
| `ttlcd-…-windows-x64.zip` | `ttlcd.exe`, `ttlcd-cli.exe` (comandos), `ffmpeg.exe` (vídeos) e `sensores/` (LibreHardwareMonitor, para a temperatura da CPU) |
| `ttlcd-…-x86_64.AppImage` | **Linux, arquivo único**: `ttlcd` + `ffmpeg`. É só dar permissão de execução e abrir |
| `ttlcd-…-linux-x64.tar.gz` | `ttlcd`, `ffmpeg` e o instalador (atalho no menu, regra udev, serviço) |

### Windows

1. Rode o `ttlcd-…-windows-x64-setup.exe` (não precisa de administrador: instala em `%LOCALAPPDATA%\Programs\ttlcd` e pode iniciar o ttlcd com o Windows), ou extraia o zip numa pasta (por exemplo `C:\Programas\ttlcd`) e abra o `ttlcd.exe`.
2. Feche antes o TT LCD Screen oficial, e o SignalRGB se ele controlar o painel: só um programa pode usar o painel por vez.
3. **Temperatura da CPU**: o Windows só expõe esse dado a um driver de hardware.
   - Se o TT LCD Screen estiver instalado, o ttlcd lê os sensores pela biblioteca que vem com ele, sem outro driver ou programa. A primeira leitura leva uns 3 segundos depois de abrir; esses sensores aparecem como `bymon.*` em `ttlcd sensors`.
   - Se não estiver, na primeira execução o ttlcd oferece **"Ativar temperatura da CPU"**:
     - o Windows pede permissão de administrador **uma única vez**;
     - o LibreHardwareMonitor incluído passa a iniciar com o Windows, minimizado, acessível só pelo próprio PC;
     - na primeira vez ele pede para instalar o driver PawnIO (aceite).

   Depois disso, CPU, placa-mãe, ventoinhas e bomba aparecem sozinhos. O ttlcd também lê do HWiNFO (*Shared Memory Support*), se você preferir usá-lo.
4. **Iniciar com o Windows**: em Configurações, marque "iniciar com o sistema" (roda `ttlcd.exe --headless`).
5. **Comandos**: o `ttlcd.exe` não abre terminal. Para os comandos da [Linha de comando](#linha-de-comando), use o `ttlcd-cli.exe`, o mesmo programa feito para o terminal, que mostra o resultado ali. Ele nunca abre o editor: sem comando, ou com `help`, `--help` ou `-h`, mostra a ajuda; com `--headless`, roda sem ícone na bandeja (pare com Ctrl+C ou `ttlcd-cli ctl quit`).

Os dados ficam em `%APPDATA%\ttlcd`.

### Linux

**AppImage (mais fácil):** baixe o `ttlcd-…-x86_64.AppImage` e rode:

```bash
chmod +x ttlcd-*-x86_64.AppImage
./ttlcd-*-x86_64.AppImage
```

Na primeira execução, se o seu usuário ainda não puder abrir o LCD, o ttlcd mostra **"Liberar acesso ao USB"**. Ele instala a regra udev pedindo sua senha uma vez (polkit). Programas como o Gear Lever ou o AppImageLauncher podem adicioná-lo ao menu de aplicativos.

**Instalador (tar.gz):**

```bash
tar -xzf ttlcd-*-linux-x64.tar.gz && cd ttlcd-*-linux-x64
sh install.sh                          # ttlcd + ffmpeg, atalho no menu, regra udev (pede sudo uma vez)
sh install.sh --service --sleep-hook   # opcional: serviço de usuário + apagar o painel na suspensão
```

- Depende só da glibc ≥ 2.28. O resto todo desktop com X11 ou Wayland já tem: libxcb, libxkbcommon e libxkbcommon-x11, que o ttlcd precisa para abrir, e Vulkan, que desenha o editor. O NVML é carregado na hora, se existir.
- As temperaturas vêm direto do kernel (hwmon), sem programa extra.
- Sem a regra udev, o LCD só abre como root.
- Para rodar sem instalar: `chmod +x ttlcd && ./ttlcd`.

## O que faz

### Editor e temas

- **Modo editor completo**, com o que você vê sendo exatamente o que vai para o LCD (mesmo renderizador):
  - widgets: texto com variáveis (`{cpu.temp:u}`), sensor, relógio/data (vários idiomas), medidor circular, barra, gráfico histórico, imagem, GIF/vídeo, retângulo, círculo e linha;
  - mover, redimensionar e girar com o mouse; seleção múltipla e por caixa; guias inteligentes de alinhamento; grade com encaixe; zoom e pan;
  - lista de temas com a imagem de cada um; camadas (ordem, mostrar/ocultar, travar, renomear com duplo clique), alinhar e distribuir;
  - copiar, colar, duplicar e desfazer/refazer (200 passos); salvamento automático;
  - estilo de texto: qualquer fonte do sistema ou embutida (Montserrat, Rajdhani), cor com transparência, negrito, alinhamento, espaçamento, sombra com desfoque e contorno;
  - medidores e barras com faixa, ângulos, espessura e gradiente de cor pelo valor.
- **Mídia ("upload")**: imagens, GIFs e vídeos (mp4, mkv, webm, mov…) como fundo ou como widget. Arraste os arquivos para a janela; eles são copiados para dentro do tema.
- **Temas**: vários temas, troca com um clique, duplicar, renomear, exportar/importar (pasta com `theme.json` e mídias). Vem com 3 temas prontos.
- **Cores da janela**: Configurações → Aparência tem cores prontas, incluindo uma clara, e deixa você escolher o destaque, o fundo, os painéis e o texto. Os temas do LCD não mudam.
- **Idiomas**: interface em inglês (padrão) e português — troque em Configurações → Geral.

### Painel

- **Painel**: brilho, rotação 0/90/180/270, desligar/ligar a tela, transmissão liga/desliga, reconexão automática e acordar a tela (`power resume`) como o app oficial. Brilho e ligar/desligar a tela ficam na barra de cima; o resto fica em Configurações → LCD, onde também dá para esconder o número de série e a versão do firmware.
- **MineCube 360**: quatro faces, cada uma com o próprio tema, painel com o cubo em 3D ao vivo, vídeos de início e de espera guardados nas faces e vídeos que dão a volta no cubo. Veja [MineCube 360](#minecube-360).
- **Sem transmissão**: Configurações → LCD escolhe entre mostrar o vídeo de espera e apagar a tela. A escolha fica gravada no painel. O botão da lua, na barra de cima, apaga a tela nos dois casos.
- **Vídeos no TH360 V3 Ultra**: o botão **Vídeos da tela** na barra de cima troca os vídeos de início e de espera. Veja [Vídeos no TH360](#vídeos-no-th360).

### Sensores

- **Sensores**: CPU (uso total e por núcleo, frequência), RAM, swap, rede, discos e GPU NVIDIA (temperatura, uso, VRAM, potência, ventoinha, clocks).
  - Linux: tudo do hwmon (temperaturas, ventoinhas, bomba, potência, tensões, GPU AMD).
  - Windows: temperaturas e ventoinhas via LibreHardwareMonitor (incluído), HWiNFO ou a biblioteca de sensores do TT LCD Screen, se ele estiver instalado.

### Em segundo plano

- **Serviço**: `ttlcd --headless` transmite sem janela; pode iniciar com o sistema; ao fechar o editor, pode continuar em segundo plano.
- **Ícone na bandeja** (como Steam/Discord): minimizar o editor manda ele para a bandeja. Clique no ícone para voltar; botão direito tem "Abrir editor", "Desligar/ligar tela" e "Sair". O ícone também aparece no modo segundo plano. Para gastar menos memória, ligue Configurações → Geral → "Economizar memória ao minimizar": o editor fecha e só o tema continua rodando.
- **Instância única**: abrir o editor com o serviço rodando faz o serviço ceder o painel. `ttlcd ctl suspend|resume|reload|quit` controla a instância em execução.
- **Atualização automática**: uma vez por dia, o ttlcd pergunta ao GitHub qual é a versão mais nova e baixa. O editor instala quando você o fecha, ou na hora com o botão **Atualizar** na barra de cima. Em segundo plano, o ttlcd instala e reinicia sozinho. Para desligar, use Configurações → Geral → "Atualizar automaticamente"; o botão "Procurar agora" continua funcionando. Cada arquivo baixado é conferido com o SHA-256 que o GitHub publica, e nada sobre você ou o seu computador é enviado. Cópias compiladas do código só avisam que existe uma versão nova.

## MineCube 360

O MineCube 360 Ultra ARGB tem quatro faces com LCD de 720×720 no bloco da bomba. Cada face é um aparelho USB separado. O ttlcd encontra as quatro e dá a elas o nome da posição no cubo: **Frente**, **Direita**, **Topo** e **Esquerda**.

Nos comandos, as faces usam os nomes em inglês: `front`, `right`, `top` e `left`. As imagens abaixo mostram a interface em inglês.

Abra um tópico para ver os detalhes:

<details>
<summary><b>Faces e temas</b></summary>

As abas na barra de cima escolhem a face que você está editando. A aba de uma face (Frente, Direita, Topo ou Esquerda) edita só aquela face; **Todas** edita todas de uma vez.

Cada face mostra o próprio tema, e editar no cubo nunca altera os temas comuns, como Clock ou Minimal:

- Escolher um tema numa aba mostra esse tema nas faces da aba. Nada é copiado.
- A primeira edição cria uma cópia para a aba: "Clock (Frente)" na aba Frente, "Clock (Todas)" na aba Todas. A edição vai para a cópia, então o tema comum e as outras faces continuam como estavam. No arquivo do tema, o nome fica em inglês, como "Clock (Front)".
- A lista de temas mostra os temas comuns e as cópias da aba atual. Para apagar uma cópia, apague-a na aba dela.
- Ao iniciar, o ttlcd apaga as cópias que nenhuma face mostra e que são idênticas a outro tema.

Cada face mantém a rotação que a Thermaltake definiu para a posição dela, por isso o controle de rotação não aparece no MineCube.

</details>

<details>
<summary><b>Painel Cubo</b></summary>

O painel Cubo, no alto do painel esquerdo, mostra um cubo 3D com a imagem ao vivo de cada face, na posição em que ela fica no cooler.

- Arraste para girar o cubo. Duplo clique volta à posição inicial.
- Clique num lado, ou na aba de uma face, para selecionar essa face. O cubo gira para mostrá-la.
- O lado selecionado tem contorno azul contínuo, e o lado virado para você, tracejado. Na aba Todas, todos os lados visíveis que têm tela ficam contornados.
- A linha embaixo do cubo diz qual lado está virado para você e qual está selecionado.
- Uma face pausada no vídeo de espera aparece escura, com a marca "em espera".

O painel Cubo, as abas das faces, o item Configurações → LCD → Vídeos das faces e a janela dele só aparecem quando o ttlcd é aberto com o cubo conectado, e somem uns 5 segundos depois que o cubo para de responder. Se você conectar o cubo com o ttlcd já aberto, feche e abra o ttlcd de novo.

</details>

<details>
<summary><b>Colocar vídeos no cubo</b></summary>

Cada face guarda dois vídeos próprios:

- **Início** toca uma vez quando o cubo liga.
- **Espera** toca sempre que nada está sendo transmitido para a face: depois do vídeo de início, quando o ttlcd ou outro programa para de transmitir e enquanto o computador dorme.

Feche antes o TT LCD Screen e o SignalRGB. O ttlcd se recusa a enviar vídeos enquanto um deles transmite para as faces, porque os quadros deles corromperiam o envio.

<p align="center"><img src="docs/images/face-videos.pt-BR.png" alt="A janela Vídeos das faces" width="760"></p>

No editor:

1. Clique em **Vídeos das faces** na barra de cima (também em Configurações → LCD e Configurações → Vídeo).
2. Na linha de uma face, ou na linha **Todas as faces**, clique em **Vídeo de início** ou **Vídeo de espera** e escolha:
   - **De um arquivo...**: qualquer MP4 no formato descrito abaixo.
   - **Vídeos da TT**: os vídeos que vêm com o TT LCD Screen, se ele estiver instalado.
   - **Conjuntos da TT (quatro faces)** (só na linha Todas as faces): os conjuntos da TT, com um vídeo para cada face.
3. Espere aparecer "arquivo guardado" no registro embaixo dos botões.
   - Depois de enviar um vídeo de **espera**, as faces ficam pausadas para o vídeo novo aparecer na hora. Clique em **Voltar a transmitir** para voltar aos seus temas.
   - Depois de enviar um vídeo de **início**, as faces reiniciam juntas, tocam o vídeo novo uma vez e voltam ao que estavam fazendo.

**Reiniciar** reinicia a face, ou as quatro juntas na linha Todas as faces. **Sincronizar espera** (linha Todas as faces) recomeça o vídeo de espera em todas as faces no mesmo instante e deixa as faces pausadas, para alinhar um vídeo que dá a volta no cubo.

Pela linha de comando, com o editor fechado:

```
ttlcd-cli standby all loop.mp4
ttlcd-cli logo front intro.mp4
```

**Formato do vídeo.** Os vídeos de início e de espera precisam seguir o formato usado pelo próprio TT LCD Screen: MP4, H.264 perfil Main ou High, 720×720 ou 1920×1920, até 30 fps, áudio AAC ou sem áudio. O ttlcd confere o arquivo antes de enviar qualquer coisa ao cubo; todos os vídeos que vêm com o TT LCD Screen passam. Para adaptar qualquer vídeo, recorte um quadrado central e converta com o ffmpeg:

```
ffmpeg -i entrada.mp4 -vf "scale=720:720:force_original_aspect_ratio=increase,crop=720:720" -r 30 -c:v libx264 -profile:v high -pix_fmt yuv420p -an -movflags +faststart saida.mp4
```

</details>

<details>
<summary><b>Vídeos que dão a volta no cubo</b></summary>

O `ttlcd-cli split` corta um vídeo montado como um cubo aberto nos quatro vídeos das faces, para uma imagem só dar a volta no cubo. O vídeo de entrada é 3:2, de preferência 2160×1440 (outros tamanhos 3:2 são redimensionados):

<p align="center"><img src="docs/images/wrap-layout.png" alt="Disposição do cubo aberto" width="540"></p>

- A linha de baixo é Esquerda, Frente, Direita, da esquerda para a direita, olhando o cubo de frente.
- Topo fica acima de Frente. A borda de baixo dele é a que encosta em Frente.
- Todos os quadros ficam em pé, como vistos de frente.
- Os cantos vazios são ignorados.

```
ttlcd-cli split cubo.mp4 saida
ttlcd-cli standby front saida\front.mp4
ttlcd-cli standby right saida\right.mp4
ttlcd-cli standby top saida\top.mp4
ttlcd-cli standby left saida\left.mp4
ttlcd-cli sync all
```

O `split` grava `front.mp4`, `right.mp4`, `top.mp4` e `left.mp4` no formato das faces e confere cada um. Ele precisa do `ffmpeg` e do `ffprobe` no PATH. O `sync all` começa os quatro vídeos de espera juntos, para a imagem se alinhar nas bordas.

Essa disposição foi feita num cubo montado com o lado sem tela para baixo. Num cubo montado de outro jeito, pode ser preciso trocar as faces.

</details>

<details>
<summary><b>Como as faces se comportam</b></summary>

- Ao ligar, cada face toca o vídeo de início e depois o de espera.
- Enquanto um programa transmite para uma face, ela mostra a transmissão. Quando a transmissão para, o vídeo de espera recomeça.
- Cada face repete o vídeo de espera por conta própria, então faces que começam em momentos diferentes vão se desencontrando. Mesmo reiniciando as quatro, uma pode começar cerca de um segundo atrasada. O **Sincronizar espera** (ou `ttlcd-cli sync all`) alinha de novo: mostra preto por um instante em todas as faces e recomeça os quatro vídeos no mesmo momento.

</details>

<details>
<summary><b>O que o ttlcd envia ao cubo</b></summary>

- **Transmissão:** quadros JPEG ao vivo, brilho e ligar/desligar a tela, como o TT LCD Screen.
- **Vídeos:** os envios de início e de espera, e o reinício da face usado pelo Reiniciar e depois de enviar um vídeo de início.
- **Nunca:** atualização de firmware, recuperação, teste de fábrica, exclusão de mídia ou mudança na rotação de uma face.

</details>

<details>
<summary><b>Limites conhecidos</b></summary>

- O MineCube só foi testado no Windows.
- Adicionar uma imagem ou vídeo a um tema comum na aba de uma face copia o arquivo para a pasta do tema comum antes de criar a cópia da aba. O tema comum não muda, mas a pasta dele fica com o arquivo sem uso.
- O painel Cubo não consegue tocar o vídeo de espera de uma face pausada, por isso desenha a face escura.
- A disposição dos vídeos que dão a volta vale para um cubo montado com o lado sem tela para baixo.

</details>

## Vídeos no TH360

O app oficial não oferece isso, mas o TH360 V3 Ultra aceita vídeos de início e de espera próprios. O de início toca uma vez quando a tela liga. O de espera vem logo depois, até a tela apagar ou algo ser transmitido para ela.

Clique em **Vídeos da tela** na barra de cima (também em Configurações → LCD e Configurações → Vídeo), escolha um MP4, e o ttlcd envia o vídeo e reinicia a tela. Pela linha de comando, com o editor fechado:

```
ttlcd-cli logo panel intro.mp4
ttlcd-cli standby panel loop.mp4
ttlcd-cli reboot panel
```

- O formato do vídeo é o mesmo do MineCube: veja "Colocar vídeos no cubo" em [MineCube 360](#minecube-360), que também traz um comando do ffmpeg para converter qualquer vídeo.
- Testado em um TH360 V3 Ultra (firmware V1.0.6), pela linha de comando no Linux e com vídeos de 4 e 5 segundos. Use por sua conta e risco.
- O ttlcd não tem um comando para restaurar os vídeos originais; para trocar um vídeo, envie outro.
- O painel guarda vídeos separados para 0°/180° e 90°/270°. Se você mudar de um grupo para o outro, ele toca os originais até você enviar os seus de novo.

## Linha de comando

```
ttlcd                         editor
ttlcd --headless [--theme ID] só transmite (serviço)
ttlcd list | info | themes | sensors
ttlcd render ID saida.png     renderiza um tema (teste)
ttlcd ctl suspend|resume|reload|quit
ttlcd --lang en|pt            idioma da interface
```

Comandos do MineCube. `<face>` é `front`, `right`, `top`, `left` ou `all`. `logo`, `standby` e `reboot` também aceitam `panel`, para o TH360 V3 Ultra:

```
ttlcd logo <face> <video.mp4>      define o vídeo de início
ttlcd standby <face> <video.mp4>   define o vídeo de espera
ttlcd reboot <face>                reinicia faces (com all, todas juntas)
ttlcd sync <face>                  recomeça juntos os vídeos de espera
ttlcd split <cubo.mp4> <pasta>     corta um vídeo de cubo aberto nos quatro vídeos das faces (requer ffmpeg)
```

`logo`, `standby`, `reboot` e `sync` se recusam a rodar enquanto o editor, o TT LCD Screen ou o SignalRGB usa as faces. No Windows, rode-os com `ttlcd-cli`.

### Variáveis em textos

`{cpu.temp}` dá o valor, `{cpu.temp:1}` dá uma casa decimal, `{gpu.usage:u}` inclui a unidade.
Para data e hora: `{time:%H:%M}` e `{date:%d/%m}`. Os IDs dos sensores aparecem no seletor (passe o mouse) e em `ttlcd sensors`.

## Compilar

```bash
cargo build --release                 # Linux ou Windows (MSVC)
cargo test                            # testes byte a byte contra o tráfego real do app oficial
```

No Linux, para compilar são precisos os pacotes de desenvolvimento de libxcb, libxkbcommon e libxkbcommon-x11 (Debian/Ubuntu: `libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev`; Arch: `libxcb libxkbcommon libxkbcommon-x11`).
Com a toolchain GNU no Windows sem Visual Studio, use o WinLibs no PATH (só pelo `dlltool` e por algumas bibliotecas de importação; o `build.rs` cuida disso).
O fluxo `release` do GitHub Actions gera os quatro pacotes e os anexa a um rascunho de release. O binário do Linux é compilado no AlmaLinux 8 (glibc 2.28).
O binário Linux também pode ser gerado a partir do Windows: `cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.28`.
Os binários do Windows também podem ser gerados no Linux com MinGW: `cargo build --release --target x86_64-pc-windows-gnu`. Isso gera o `ttlcd.exe` e o `ttlcd-cli.exe`.

<details>
<summary><b>Estrutura</b></summary>

```
src/protocol.rs   frames de controle (0x5A, byte-stuffing, checksum) e blocos JPEG (0x5C)
src/hid/          HID sem dependências C: hidraw (Linux) e SetupAPI/HID.dll (Windows)
src/device.rs     thread do painel: handshake, acordar, tempo real, keep-alive, reconexão
src/faces.rs      faces do MineCube: uma thread de painel e um motor por face, tema por face
src/logo.rs       MineCube: envio dos vídeos de início/espera, reinício, sincronização
src/mp4spec.rs    confere se um vídeo está no formato das faces
src/split.rs      corta um vídeo de cubo aberto nos quatro vídeos das faces
src/render/       renderizador (tiny-skia + ab_glyph), mídia (imagem, GIF, vídeo via ffmpeg)
src/engine.rs     ritmo de quadros por prazo, JPEG com qualidade adaptativa, prévia
src/sensors/      sysinfo, hwmon, NVML, LibreHardwareMonitor, HWiNFO, biblioteca de sensores do TT LCD Screen
src/gui/          editor (GPUI): canvas, propriedades, camadas, temas, configurações, painel Cubo, janela Vídeos das faces
src/i18n.rs       inglês / português
```

</details>

## Créditos

Desenvolvido por [madebybit](https://github.com/madebybit), com engenharia reversa e código feitos em conjunto com o Claude (Anthropic).

Suporte ao MineCube 360 feito por [jedis00](https://github.com/jedis00).

## Licença

O ttlcd é distribuído sob a [licença MIT](LICENSE). Os componentes e as fontes que vêm com ele têm licenças próprias, listadas em [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
