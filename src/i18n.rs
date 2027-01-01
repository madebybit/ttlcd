//! UI languages: English (source / default) and Brazilian Portuguese.
//! `t("English text")` returns the text in the current language; `tf` fills `{}` placeholders.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::LazyLock;

static LANG: AtomicU8 = AtomicU8::new(0); // 0 = en, 1 = pt

pub const LANGUAGES: &[(&str, &str)] = &[("en", "English"), ("pt", "Português (Brasil)")];

pub fn set_lang(code: &str) {
    LANG.store(if code.to_ascii_lowercase().starts_with("pt") { 1 } else { 0 }, Ordering::Relaxed);
}
pub fn is_pt() -> bool {
    LANG.load(Ordering::Relaxed) == 1
}

pub fn t(s: &'static str) -> &'static str {
    if !is_pt() {
        return s;
    }
    PT.get(s).copied().unwrap_or(s)
}

/// Translate a runtime string (exact match), e.g. device state messages.
pub fn t_dyn(s: &str) -> String {
    if !is_pt() {
        return s.to_string();
    }
    PT.get(s).map(|x| x.to_string()).unwrap_or_else(|| s.to_string())
}

/// Translate a template and replace each `{}` with the next argument.
pub fn tf(template: &'static str, args: &[&dyn std::fmt::Display]) -> String {
    let mut out = String::new();
    let mut it = args.iter();
    let mut rest = t(template);
    while let Some(i) = rest.find("{}") {
        out.push_str(&rest[..i]);
        if let Some(a) = it.next() {
            out.push_str(&a.to_string());
        }
        rest = &rest[i + 2..];
    }
    out.push_str(rest);
    out
}

/// Sensor labels/groups are generated in English; translate them word by word for display.
pub fn sensor_text(s: &str) -> String {
    if !is_pt() {
        return s.to_string();
    }
    const WORDS: &[(&str, &str)] = &[
        ("CPU usage", "CPU uso"),
        ("CPU frequency", "CPU frequência"),
        ("CPU temperature", "CPU temperatura"),
        ("RAM usage", "RAM uso"),
        ("RAM used", "RAM usada"),
        ("RAM total", "RAM total"),
        ("RAM free", "RAM livre"),
        ("Swap usage", "Swap uso"),
        ("Network download", "Rede download"),
        ("Network upload", "Rede upload"),
        ("memory controller", "controlador de memória"),
        ("VRAM usage", "VRAM uso"),
        ("VRAM used", "VRAM usada"),
        ("memory clock", "clock da memória"),
        ("temperature", "temperatura"),
        ("usage", "uso"),
        ("power", "potência"),
        ("fan", "ventoinha"),
        ("used", "usado"),
        ("free", "livre"),
        ("Core", "Núcleo"),
        ("Disk", "Disco"),
        ("Disks", "Discos"),
        ("Memory", "Memória"),
        ("Network", "Rede"),
        ("System", "Sistema"),
        ("Temperatures", "Temperaturas"),
        ("Uptime", "Tempo ligado"),
    ];
    let mut out = s.to_string();
    for (en, pt) in WORDS {
        // whole-word replacement
        let mut res = String::new();
        let mut rest = out.as_str();
        while let Some(i) = rest.find(en) {
            let before_ok = i == 0 || !rest[..i].chars().last().unwrap().is_alphanumeric();
            let after = &rest[i + en.len()..];
            let after_ok = after.chars().next().map_or(true, |c| !c.is_alphanumeric());
            res.push_str(&rest[..i]);
            res.push_str(if before_ok && after_ok { pt } else { en });
            rest = after;
        }
        res.push_str(rest);
        out = res;
    }
    out
}

static PT: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    HashMap::from([
        // ---- menus / top bar
        ("Quit", "Sair"),
        ("Snap to grid", "Encaixar na grade"),
        ("Smart guides (Alt disables)", "Guias inteligentes (Alt desativa)"),
        ("Stream to the LCD", "Transmitir para o LCD"),
        ("Shortcuts and tips", "Atalhos e dicas"),
        // ---- USB permission (Linux)
        ("USB access granted", "Acesso ao USB liberado"),
        ("Not granted: {}", "Não liberado: {}"),
        ("USB permission for the LCD", "Permissão USB para o LCD"),
        ("No Thermaltake LCD is connected.", "Nenhum LCD Thermaltake conectado."),
        ("The LCD was found ({}), but your user is not allowed to open it. Linux needs a udev rule for that, installed once with administrator permission.", "O LCD foi encontrado ({}), mas o seu usuário não tem permissão para abri-lo. O Linux precisa de uma regra udev para isso, instalada uma vez com permissão de administrador."),
        ("Waiting for the password…", "Aguardando a senha…"),
        ("Or run these commands in a terminal:", "Ou rode estes comandos num terminal:"),
        ("password prompt cancelled or not authorized", "pedido de senha cancelado ou não autorizado"),
        ("no password agent (polkit) is running; use the commands below in a terminal", "nenhum agente de senha (polkit) está rodando; use os comandos abaixo num terminal"),
        // ---- tray
        ("Open editor", "Abrir editor"),
        ("Turn screen on", "Ligar tela"),
        ("Turn screen off", "Desligar tela"),
        ("Minimize", "Minimizar"),
        ("Language", "Idioma"),
        ("Rotation", "Rotação"),
        // ---- left panel
        ("Themes", "Temas"),
        ("Layers", "Camadas"),
        ("Delete theme", "Excluir tema"),
        ("Rename", "Renomear"),
        ("New theme", "Novo tema"),
        ("My theme", "Meu tema"),
        ("{} (copy)", "{} (cópia)"),
        ("{} copy", "{} cópia"),
        ("Send backward", "Recuar"),
        ("Bring forward", "Avançar"),
        ("Show/hide", "Mostrar/ocultar"),
        ("Lock", "Travar"),
        // ---- right panel
        ("{} items selected", "{} itens selecionados"),
        ("Drag on the canvas to move them together; right-click for order, lock, duplicate.", "Arraste no canvas para mover juntos; use o menu do botão direito para ordem, travar, duplicar."),
        ("filter…", "filtrar…"),
        // ---- bottom bar
        // ---- toasts
        ("Theme saved", "Tema salvo"),
        ("Theme imported", "Tema importado"),
        ("Error saving: {}", "Erro ao salvar: {}"),
        ("{} item(s) copied", "{} item(ns) copiado(s)"),
        ("Failed to import theme: {}", "Falha ao importar tema: {}"),
        ("Failed to import {}: {}", "Falha ao importar {}: {}"),
        ("Failed: {}", "Falha: {}"),
        ("Exported to {}", "Exportado para {}"),
        ("Cannot delete the only theme", "Não é possível excluir o único tema"),
        ("Enabling… the temperature shows up in a few seconds", "Ativando… a temperatura aparece em alguns segundos"),
        ("Not enabled: {}", "Não ativado: {}"),
        // ---- settings
        ("Settings", "Configurações"),
        ("JPEG quality", "Qualidade JPEG"),
        ("automatic", "automático"),
        ("using {}", "usando {}"),
        ("Sensor interval", "Intervalo sensores"),
        ("Date language", "Idioma das datas"),
        ("When nothing is streaming", "Sem transmissão"),
        ("Data folder", "Pasta de dados"),
        ("Close the original TT LCD Screen: only one program can use the panel.", "Feche o TT LCD Screen original: só um programa pode usar o painel."),
        // ---- CPU help
        ("CPU temperature", "Temperatura da CPU"),
        ("CPU temperature on Windows", "Temperatura da CPU no Windows"),
        ("Windows does not provide the CPU temperature without a hardware driver. The official TT LCD Screen uses a licensed copy of HWiNFO running as administrator for that.", "O Windows não fornece a temperatura da CPU sem um driver de hardware. O TT LCD Screen oficial usa uma cópia licenciada do HWiNFO e roda como administrador para isso."),
        ("ttlcd ships LibreHardwareMonitor (open source). Enable it once:", "O ttlcd já traz o LibreHardwareMonitor (código aberto). Ative uma vez:"),
        ("Windows asks for administrator permission only once. LibreHardwareMonitor then starts with Windows (minimized); the first time it may ask to install the PawnIO driver: accept it.", "O Windows vai pedir permissão de administrador uma única vez. O LibreHardwareMonitor passa a iniciar junto com o Windows (minimizado), e na primeira vez ele pode pedir para instalar o driver PawnIO: aceite."),
        ("Alternatives (if you prefer another program):", "Alternativas (se preferir usar outro programa):"),
        ("ttlcd reads automatically from one of these free programs while it is running (nothing to configure):", "O ttlcd lê automaticamente de um destes programas gratuitos quando ele estiver aberto (não precisa configurar nada):"),
        ("Option 1: HWiNFO", "Opção 1: HWiNFO"),
        ("Install it, open in \"Sensors only\" mode and, in Settings, check \"Shared Memory Support\". To avoid opening it every time, also check \"Auto Start\" and \"Minimize Sensors on Startup\".", "Instale, abra em \"Sensors only\" e, em Settings, marque \"Shared Memory Support\". Para não precisar abrir sempre, marque também \"Auto Start\" e \"Minimize Sensors on Startup\"."),
        ("Download HWiNFO", "Baixar HWiNFO"),
        ("Option 2: LibreHardwareMonitor (open source)", "Opção 2: LibreHardwareMonitor (código aberto)"),
        ("Run it as administrator and enable Options → Remote Web Server → Run (port 8085). To start it with Windows: Options → Run On Windows Startup.", "Abra como administrador e ligue Options → Remote Web Server → Run (porta 8085). Para iniciar junto com o Windows: Options → Run On Windows Startup."),
        ("Download LibreHardwareMonitor", "Baixar LibreHardwareMonitor"),
        ("Waiting... active sources: {}", "Aguardando... fontes ativas: {}"),
        ("none", "nenhuma"),
        // ---- help window
        ("Editing", "Editar"),
        (
            "Click / Shift+click     select / add to selection\nDrag on empty area     box selection\nDrag handles           resize (Shift keeps ratio)\nRound handle           rotate (Shift: 15° steps)\nAlt while moving       disables smart guides\nArrows / Shift+arrows  move 1 px / 10 px\nCtrl+wheel / middle    zoom / pan the view\nRight click            order, duplicate, lock, delete",
            "Clique / Shift+clique   selecionar / adicionar à seleção\nArrastar no vazio      seleção por caixa\nArrastar alças         redimensionar (Shift mantém proporção)\nAlça redonda           girar (Shift: passos de 15°)\nAlt ao mover           desliga guias inteligentes\nSetas / Shift+setas    mover 1 px / 10 px\nCtrl+roda / botão meio zoom / mover a vista\nBotão direito          ordem, duplicar, travar, excluir",
        ),
        (
            "Ctrl+Z / Ctrl+Y   undo / redo\nCtrl+C/X/V/D      copy, cut, paste, duplicate\nCtrl+A            select all\nDel               delete\nCtrl+S            save\nCtrl+G            grid",
            "Ctrl+Z / Ctrl+Y   desfazer / refazer\nCtrl+C/X/V/D      copiar, recortar, colar, duplicar\nCtrl+A            selecionar tudo\nDel               excluir\nCtrl+S            salvar\nCtrl+G            grade",
        ),
        (
            "{cpu.temp}       value, no decimals\n{cpu.temp:1}     1 decimal\n{gpu.usage:u}    with unit\n{time:%H:%M}     time   {date:%d/%m}  date",
            "{cpu.temp}       valor sem casas\n{cpu.temp:1}     1 casa decimal\n{gpu.usage:u}    com unidade\n{time:%H:%M}     hora   {date:%d/%m}  data",
        ),
        ("Drop images, GIFs and videos on the window to add them; drop a theme.json to import a theme.", "Arraste imagens, GIFs e vídeos para a janela para adicioná-los; arraste um theme.json para importar um tema."),
        // ---- modals
        ("Create", "Criar"),
        ("Cancel", "Cancelar"),
        ("Rename theme", "Renomear tema"),
        ("Delete \"{}\" and its media? This cannot be undone.", "Excluir \"{}\" e suas mídias? Não dá para desfazer."),
        ("Delete", "Excluir"),
        // ---- canvas context menu
        // ---- widget types / add buttons
        ("Text", "Texto"),
        ("Sensor", "Sensor"),
        ("Clock", "Relógio"),
        ("Gauge", "Medidor"),
        ("Bar", "Barra"),
        ("Graph", "Gráfico"),
        ("Image", "Imagem"),
        ("GIF/Video", "GIF/Vídeo"),
        ("Shape", "Forma"),
        // ---- properties
        ("Position and size", "Posição e tamanho"),
        ("Size", "Tamanho"),
        ("Opacity", "Opacidade"),
        ("Align", "Alinhar"),
        ("Left", "Esquerda"),
        ("Horizontal center", "Centro horizontal"),
        ("Right", "Direita"),
        ("Top", "Topo"),
        ("Vertical center", "Centro vertical"),
        ("Bottom", "Base"),
        ("Full screen", "Tela inteira"),
        ("Content", "Conteúdo"),
        ("{cpu.temp} value · {cpu.temp:1u} 1 decimal + unit · {time:%H:%M}", "{cpu.temp} valor · {cpu.temp:1u} 1 casa + unidade · {time:%H:%M}"),
        ("Decimals", "Casas"),
        ("unit", "unidade"),
        ("Format", "Formato"),
        ("%H hour · %M min · %S sec · %d day · %m month · %Y year · %a/%A weekday · %b/%B month name", "%H hora · %M min · %S seg · %d dia · %m mês · %Y ano · %a/%A dia da semana · %b/%B mês"),
        ("Range", "Faixa"),
        ("min ", "mín "),
        ("max ", "máx "),
        ("Arc", "Arco"),
        ("start ", "início "),
        ("sweep ", "abertura "),
        ("Thickness", "Espessura"),
        ("Round ends", "Pontas redondas"),
        ("Colors", "Cores"),
        ("track", "fundo"),
        ("Color at maximum (gradient)", "Cor no máximo (gradiente)"),
        ("Value", "Valor"),
        ("show", "mostrar"),
        ("Scale", "Escala"),
        ("Window", "Janela"),
        ("Line", "Linha"),
        ("Fill", "Preench."),
        ("background", "fundo"),
        ("no file", "nenhum arquivo"),
        ("Fit", "Ajuste"),
        ("Cover", "Preencher"),
        ("Contain", "Ajustar"),
        ("Stretch", "Esticar"),
        ("Corners", "Cantos"),
        ("GIFs and videos (mp4, mkv, webm…) animate; video uses ffmpeg.", "GIF e vídeo (mp4, mkv, webm…) animam; vídeo usa ffmpeg."),
        ("Rectangle", "Retângulo"),
        ("Ellipse", "Elipse"),
        ("Fill color", "Preenchimento"),
        ("Border", "Borda"),
        ("Theme", "Tema"),
        ("Name", "Nome"),
        ("used with GIF/video; 60 reduces tearing on the panel", "usado com GIF/vídeo; 60 reduz rasgos no painel"),
        ("Background", "Fundo"),
        ("Color", "Cor"),
        ("Gradient", "Gradiente"),
        ("Angle", "Ângulo"),
        ("Media", "Mídia"),
        ("Failed to import: {}", "Falha ao importar: {}"),
        // ---- text style
        ("Font", "Fonte"),
        ("Font size", "Tamanho"),
        ("Choose a font file", "Escolher arquivo de fonte"),
        ("Fonts", "Fontes"),
        ("Bold", "Negrito"),
        ("Alignment", "Alinhamento"),
        ("Spacing", "Espaçamento"),
        ("line", "linha"),
        ("Shadow", "Sombra"),
        ("Outline", "Contorno"),
        ("choose sensor", "escolher sensor"),
        ("{} (no reading)", "{} (sem leitura)"),
        (" (built-in)", " (embutida)"),
        // ---- device states
        ("handshake", "handshake"),
        ("waking the screen", "acordando a tela"),
        ("enabling real-time mode", "ativando modo tempo real"),
        ("streaming", "transmitindo"),
        ("screen off", "painel desligado"),
        ("Thermaltake LCD not found", "LCD Thermaltake não encontrado"),
        ("send failed: {}", "envio falhou: {}"),
        // ---- media / render errors
        ("file not found: {}", "arquivo não encontrado: {}"),
        ("ffmpeg not found (needed for video)", "ffmpeg não encontrado (necessário para vídeo)"),
        ("ffmpeg could not open the video", "ffmpeg não conseguiu abrir o vídeo"),
        ("empty GIF", "GIF vazio"),
        ("invalid size", "tamanho inválido"),
        ("invalid format", "formato inválido"),
        // ---- MineCube
        ("Front face", "Frente"),
        ("Right face", "Direita"),
        ("Top face", "Topo"),
        ("Left face", "Esquerda"),
        ("All", "Todas"),
        ("All faces", "Todas as faces"),
        ("Click a face to edit it; drag to turn the cube; double-click resets the view.", "Clique numa face para editá-la; arraste para girar o cubo; duplo clique volta à posição inicial."),
        ("not connected", "não conectada"),
        ("standby", "em espera"),
        ("no picture yet", "sem imagem ainda"),
        ("Facing:", "À vista:"),
        ("Selected:", "Selecionada:"),
        ("The faces show different themes: pick a theme to put it on all four", "As faces mostram temas diferentes: escolha um tema para colocar nas quatro"),
        ("paused for a file upload", "pausada para envio de arquivo"),
        ("reconnecting", "reconectando"),
        ("Face videos", "Vídeos das faces"),
        ("Screen videos", "Vídeos da tela"),
        ("Appearance", "Aparência"),
        ("Night blue", "Azul noite"),
        ("Violet", "Violeta"),
        ("Green", "Verde"),
        ("Red", "Vermelho"),
        ("Orange", "Laranja"),
        ("Gray", "Cinza"),
        ("Black", "Preto"),
        ("Light", "Claro"),
        ("Accent", "Destaque"),
        ("buttons, switches and what is selected", "botões, chaves e o que está selecionado"),
        ("Window background", "Fundo da janela"),
        ("behind the panels", "atrás dos painéis"),
        ("Panels", "Painéis"),
        ("the cards, menus and this window", "os cartões, os menus e esta janela"),
        ("if it cannot be read on the panels, black or white is used", "se não der para ler nos painéis, vira preto ou branco"),
        ("Colors of this window only; the themes on the LCD do not change.", "Cores só desta janela; os temas do LCD não mudam."),
        ("The boot and standby videos stored in the cooler", "Os vídeos de início e de espera gravados no cooler"),
        ("The boot video plays once when the screen turns on. The standby video comes after it, until the screen turns off or something streams to it. Sending one replaces the current one and restarts the screen.", "O vídeo de início toca uma vez quando a tela liga. O de espera vem depois dele, até a tela apagar ou algo ser transmitido para ela. Enviar um substitui o atual e reinicia a tela."),
        ("Working; the LCD is paused meanwhile.", "Trabalhando; o LCD fica pausado enquanto isso."),
        ("Boot plays once at power-on. Standby plays whenever nothing is streaming to the face: after the boot video, when this app or another one stops, and while the computer sleeps.", "O vídeo de início toca uma vez ao ligar. O de espera toca sempre que nada está sendo transmitido para a face: depois do vídeo de início, quando este ou outro programa para de transmitir e enquanto o computador dorme."),
        ("Accepted: MP4, H.264 Main or High, 720x720 or 1920x1920, 30 fps or lower, AAC or no audio.", "Aceita: MP4, H.264 Main ou High, 720x720 ou 1920x1920, até 30 fps, áudio AAC ou sem áudio."),
        ("TT's own videos were not found, so only files can be chosen.", "Os vídeos da TT não foram encontrados, então só dá para escolher arquivos."),
        ("Positions (left, center, right, top)", "Posições (esquerda, centro, direita, topo)"),
        ("Boot video", "Vídeo de início"),
        ("Standby video", "Vídeo de espera"),
        ("From a file...", "De um arquivo..."),
        ("MP4 video", "Vídeo MP4"),
        ("TT four-face sets", "Conjuntos da TT (quatro faces)"),
        ("TT videos", "Vídeos da TT"),
        ("Restart", "Reiniciar"),
        ("Sync standby", "Sincronizar espera"),
        ("Restart the standby video on every face at the same moment and keep the faces paused so it stays on screen.", "Recomeça o vídeo de espera em todas as faces no mesmo instante e deixa as faces pausadas, para ele continuar na tela."),
        ("The faces are paused and show their standby video.", "As faces estão pausadas e mostram o vídeo de espera."),
        ("Resume streaming", "Voltar a transmitir"),
        ("Working; a face is paused while its file goes to it.", "Trabalhando; cada face fica pausada enquanto recebe o arquivo."),
        // ---- MineCube: log lines of the Face videos window
        ("refused: {} does not match the face format: {}", "recusado: {} não está no formato das faces: {}"),
        ("refused: {}: {}", "recusado: {}: {}"),
        ("refused: {} is running and streams to the faces; exit it from the tray first", "recusado: {} está aberto e transmite para as faces; feche-o pela bandeja antes"),
        ("failed: {}", "falhou: {}"),
        ("the face did not pause", "a face não pausou"),
        ("did not come back within 60 s", "não voltou em 60 s"),
        ("no answer", "sem resposta"),
        ("timeout", "tempo esgotado"),
        ("restarting", "reiniciando"),
        ("standby restarted", "vídeo de espera recomeçado"),
        ("back online after {}", "voltou depois de {}"),
        ("file stored in {}", "arquivo guardado em {}"),
        ("sent {} blocks", "{} blocos enviados"),
        ("custom boot video set; it plays at the next power-on", "vídeo de início definido; toca na próxima vez que ligar"),
        ("custom standby video set; it plays whenever nothing is streaming to the face", "vídeo de espera definido; toca sempre que nada está sendo transmitido para a face"),
        // ---- MineCube: video format problems
        ("video does not match the face format: {}", "o vídeo não está no formato das faces: {}"),
        ("face {} failed: {}", "face {} falhou: {}"),
        ("not an MP4 file", "não é um arquivo MP4"),
        ("QuickTime .mov file (needs MP4)", "arquivo .mov do QuickTime (precisa ser MP4)"),
        ("video codec {} (needs H.264 avc1)", "codec de vídeo {} (precisa ser H.264 avc1)"),
        ("size {}x{} (needs 720x720 or 1920x1920)", "tamanho {}x{} (precisa ser 720x720 ou 1920x1920)"),
        ("H.264 profile {} (needs Main 77 or High 100)", "perfil H.264 {} (precisa ser Main 77 ou High 100)"),
        ("pixel format chroma {} {}-bit (needs 4:2:0 8-bit, yuv420p)", "formato de pixel {} de {} bits (precisa ser 4:2:0 de 8 bits, yuv420p)"),
        ("unreadable H.264 parameters", "parâmetros H.264 ilegíveis"),
        ("{} frames per second (needs 30 or lower)", "{} quadros por segundo (precisa ser 30 ou menos)"),
        ("audio codec {} is not AAC (needs AAC or no audio)", "codec de áudio {} não é AAC (precisa ser AAC ou sem áudio)"),
        ("{} video tracks (needs exactly 1)", "{} faixas de vídeo (precisa ter só 1)"),
        // ---- misc
        ("LibreHardwareMonitor not found in ttlcd's 'sensores' folder", "LibreHardwareMonitor não encontrado na pasta 'sensores' do ttlcd"),
        ("administrator request cancelled or denied", "pedido de administrador cancelado ou negado"),
        ("could not open the registry", "não foi possível abrir o registro"),
        ("theme not found", "tema não encontrado"),
        ("1 decimal", "1 casa decimal"),
        ("About", "Sobre"),
        ("Active sources", "Fontes ativas"),
        ("Alt while moving", "Alt enquanto move"),
        ("Animation", "Animação"),
        ("Arrows", "Setas"),
        ("Blur", "Desfoque"),
        ("Brightness", "Brilho"),
        ("Brightness: {}%", "Brilho: {}%"),
        ("Bring to front", "Trazer para a frente"),
        ("Choose…", "Escolher…"),
        ("Circle", "Círculo"),
        ("Click", "Clique"),
        ("Click a sensor to put it on the screen.", "Clique em um sensor para colocá-lo na tela."),
        ("Close (Esc)", "Fechar (Esc)"),
        ("Copied", "Copiado"),
        ("Copy", "Copiar"),
        ("Ctrl + wheel", "Ctrl + roda do mouse"),
        ("Delete…", "Excluir…"),
        ("Deselect (Esc)", "Tirar a seleção (Esc)"),
        ("Direction", "Direção"),
        ("Drag a handle", "Arrastar uma alça"),
        ("Drag an empty area", "Arrastar na área vazia"),
        ("Drawing", "Desenho"),
        ("Duplicate", "Duplicar"),
        ("Editor", "Editor"),
        ("Effects", "Efeitos"),
        ("Enable CPU temperature now", "Ativar a temperatura da CPU agora"),
        ("Export theme…", "Exportar tema…"),
        ("Extra text", "Texto extra"),
        ("Fit to the window (Ctrl+0)", "Ajustar à janela (Ctrl+0)"),
        ("General", "Geral"),
        ("Grant USB access (asks for your password)", "Liberar o acesso USB (pede a sua senha)"),
        ("Grid (Ctrl+G)", "Grade (Ctrl+G)"),
        ("Grid size", "Tamanho da grade"),
        ("Hide the serial number", "Esconder o número de série"),
        ("Horizontal", "Horizontal"),
        ("How to enable", "Como ativar"),
        ("Import theme…", "Importar tema…"),
        ("Insert a sensor", "Inserir um sensor"),
        ("Keep running when the window closes", "Continuar ao fechar a janela"),
        ("LCD", "LCD"),
        ("Lock/unlock", "Travar/destravar"),
        ("Menu", "Menu"),
        ("Middle button", "Botão do meio"),
        ("Minimize to the tray", "Minimizar para a bandeja"),
        ("Save memory when minimized", "Economizar memória ao minimizar"),
        ("closes the editor and leaves only the theme running; the LCD may blink when minimizing and reopening", "fecha o editor e deixa só o tema rodando; o LCD pode piscar ao minimizar e ao reabrir"),
        ("New theme…", "Novo tema…"),
        ("No CPU temperature: how to enable", "Sem temperatura da CPU: como ativar"),
        ("No USB permission for the LCD: fix", "Sem permissão USB para o LCD: corrigir"),
        ("Nothing found.", "Nada encontrado."),
        ("Nothing here yet. Add something with the bar under the screen.", "Ainda não há nada aqui. Adicione algo pela barra embaixo da tela."),
        ("Offset", "Distância"),
        ("On the screen", "Na tela"),
        ("Open", "Abrir"),
        ("Update automatically", "Atualizar automaticamente"),
        ("looks for a new version on GitHub once a day and installs it when you close ttlcd", "procura uma versão nova no GitHub uma vez por dia e instala quando você fecha o ttlcd"),
        ("Installed version", "Versão instalada"),
        ("Check now", "Procurar agora"),
        ("Update now", "Atualizar agora"),
        ("looking for a new version…", "procurando uma versão nova…"),
        ("this is the newest version", "esta é a versão mais nova"),
        ("version {} is available", "a versão {} está disponível"),
        ("version {} is available; download it from the project page", "a versão {} está disponível; baixe na página do projeto"),
        ("downloading version {}: {}%", "baixando a versão {}: {}%"),
        ("version {} is ready and will be installed when you close ttlcd", "a versão {} está pronta e será instalada quando você fechar o ttlcd"),
        ("Update to {}", "Atualizar para {}"),
        ("Downloading… {}%", "Baixando… {}%"),
        ("Updating…", "Atualizando…"),
        ("Updating… ttlcd closes and opens again by itself", "Atualizando… o ttlcd fecha e abre de novo sozinho"),
        ("Not updated: {}", "Não atualizado: {}"),
        ("ttlcd was updated to version {}", "O ttlcd foi atualizado para a versão {}"),
        ("the downloaded file is damaged", "o arquivo baixado está com defeito"),
        ("Open themes folder", "Abrir a pasta dos temas"),
        ("Paste here", "Colar aqui"),
        ("Position", "Posição"),
        ("Project page", "Página do projeto"),
        ("Reading the sensors…", "Lendo os sensores…"),
        ("Redo (Ctrl+Y)", "Refazer (Ctrl+Y)"),
        ("Rename…", "Renomear…"),
        ("Right click", "Botão direito"),
        ("Round handle", "Alça redonda"),
        ("Save", "Salvar"),
        ("Saving…", "Salvando…"),
        ("Screen off", "Tela desligada"),
        ("Screen on", "Tela ligada"),
        ("Select all", "Selecionar tudo"),
        ("Send to back", "Enviar para trás"),
        ("Sending", "Envio"),
        ("Sensors", "Sensores"),
        ("Serial number", "Número de série"),
        ("Shortcuts", "Atalhos"),
        ("Show", "Mostrar"),
        ("Show the grid", "Mostrar a grade"),
        ("Show the value", "Mostrar o valor"),
        ("Smart guides", "Guias inteligentes"),
        ("Start with the system", "Iniciar com o sistema"),
        ("Text style", "Estilo do texto"),
        ("Text with live values", "Texto com valores ao vivo"),
        ("The LCD is accessible.", "O acesso ao LCD está liberado."),
        ("This theme", "Este tema"),
        ("Undo (Ctrl+Z)", "Desfazer (Ctrl+Z)"),
        ("Vertical", "Vertical"),
        ("Video", "Vídeo"),
        ("Windows needs a helper program for it", "o Windows precisa de um programa auxiliar para isso"),
        ("Working: CPU {} °C", "Funcionando: CPU {} °C"),
        ("Zoom in", "Aproximar"),
        ("Zoom out", "Afastar"),
        ("address of its web server; only needed when it is not the standard one", "endereço do servidor web dele; só é preciso quando não é o padrão"),
        ("after", "depois"),
        ("also the firmware version; useful for screenshots", "e também a versão do firmware; útil para capturas de tela"),
        ("background: {}", "fundo: {}"),
        ("before", "antes"),
        ("copy, cut and paste", "copiar, recortar e colar"),
        ("custom", "personalizado"),
        ("date", "data"),
        ("delete", "excluir"),
        ("duplicate", "duplicar"),
        ("ffmpeg plays the videos in themes. GIFs work without it.", "O ffmpeg toca os vídeos dos temas. GIFs funcionam sem ele."),
        ("fit to the window", "ajustar à janela"),
        ("higher is sharper and sends more data", "mais alto é mais nítido e envia mais dados"),
        ("how often temperatures and usage are read", "de quanto em quanto tempo as temperaturas e o uso são lidos"),
        ("items move in steps of the grid", "os itens andam em passos da grade"),
        ("lines items up with each other; hold Alt to turn off while moving", "alinha os itens entre si; segure Alt para desligar enquanto move"),
        ("looking for the LCD…", "procurando o LCD…"),
        ("move 1 px; with Shift, 10 px", "mover 1 px; com Shift, 10 px"),
        ("move the view", "mover a vista"),
        ("names of days and months on the LCD", "nomes de dias e meses no LCD"),
        ("not found: videos will not play", "não encontrado: os vídeos não vão tocar"),
        ("order, duplicate, lock, delete", "ordem, duplicar, travar, excluir"),
        ("resize; Shift keeps the proportions", "redimensionar; Shift mantém a proporção"),
        ("rotate; Shift goes in 15° steps", "girar; Shift anda de 15° em 15°"),
        ("save", "salvar"),
        ("select all", "selecionar tudo"),
        ("select everything in the box", "selecionar tudo dentro da caixa"),
        ("select; with Shift, add to the selection", "selecionar; com Shift, soma à seleção"),
        ("sends the theme to the cooler", "envia o tema para o cooler"),
        ("show the grid", "mostrar a grade"),
        ("the boot and standby videos stored in the cooler", "os vídeos de início e de espera guardados no cooler"),
        ("the minimize button hides the window next to the clock", "o botão de minimizar esconde a janela ao lado do relógio"),
        ("the theme shows on the LCD without opening this window", "o tema aparece no LCD sem abrir esta janela"),
        ("the theme stays on the LCD, in the background", "o tema fica no LCD, em segundo plano"),
        ("time", "hora"),
        ("to", "até"),
        ("turns the LCD on and off; themes are kept", "liga e desliga o LCD; os temas são mantidos"),
        ("turns the picture to match how the pump was mounted", "gira a imagem conforme a posição em que a bomba foi montada"),
        ("turns the smart guides off", "desliga as guias inteligentes"),
        ("undo and redo", "desfazer e refazer"),
        ("value, no decimals", "valor, sem casas decimais"),
        ("version {}", "versão {}"),
        ("what the LCD shows with this app closed", "o que o LCD mostra com este programa fechado"),
        ("with unit", "com unidade"),
        ("zoom", "aproximar e afastar"),
        ("{} sensors found", "{} sensores encontrados"),
    ])
});

#[cfg(test)]
mod tests {
    #[test]
    fn translations_keep_their_placeholders() {
        for (en, pt) in super::PT.iter() {
            assert_eq!(en.matches("{}").count(), pt.matches("{}").count(), "{en}");
        }
    }

    /// Every fixed text of the editor has a translation.
    #[test]
    fn editor_texts_are_translated() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/gui");
        let mut seen = 0;
        for f in std::fs::read_dir(dir).unwrap().flatten() {
            let src = std::fs::read_to_string(f.path()).unwrap();
            for call in [" t(\"", "(t(\"", " tf(\"", "(tf(\"", "section(\""] {
                for part in src.split(call).skip(1) {
                    // up to the first quote that is not escaped
                    let end = (0..part.len()).find(|&i| part.as_bytes()[i] == b'"' && (i == 0 || part.as_bytes()[i - 1] != b'\\')).unwrap();
                    let key = part[..end].replace("\\\"", "\"");
                    assert!(super::PT.contains_key(key.as_str()), "{}: {key}", f.path().display());
                    seen += 1;
                }
            }
        }
        assert!(seen > 150);
    }
}
