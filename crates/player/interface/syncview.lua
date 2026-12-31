-- Lo que se ve sobre el vídeo: controles, avisos, chat y la pantalla de espera.
--
-- La app cuenta cómo está la sala en la propiedad `user-data/syncview` y envía los avisos con
-- `script-message-to syncview`. Los nombres y los textos los escriben otras personas: nunca se
-- dibujan sin pasar por `plain`.

local HIDE_AFTER = 2.2
local FADE = 0.14
local NOTICE_TIME = 3.5
local CHAT_TIME = 7
local MAX_BUBBLES = 3
local MAX_FACES = 5
local MAX_MENU_ROWS = 8
local JUMP = 5

local REGULAR, BOLD, ICONS = "Figtree Medium", "Figtree Bold", "lucide"

local ICON = {
    volume = "\u{e1ab}", quiet = "\u{e1aa}", muted = "\u{e1ac}", captions = "\u{e3a4}",
    audio = "\u{e55a}", maximize = "\u{e112}", minimize = "\u{e11a}", close = "\u{e1b2}",
    minus = "\u{e11c}", square = "\u{e167}", copy = "\u{e09e}", check = "\u{e06c}",
    back = "\u{e148}", forward = "\u{e149}",
}

-- Solo negro, blanco y grises: `card` tiñe los paneles, `ink` es la tinta, `paper` lo que va sobre
-- ella y `page` el fondo sin vídeo. `tint` es lo opaco que es el cristal. Lo que lo separa del fondo
-- es de día el brillo de su borde, `rim`, y de noche una sombra, `shade`.
local THEMES = {
    dark = { page = "161616", card = "262626", paper = "000000", ink = "FFFFFF", tint = 0.7, shade = 0.42 },
    light = { page = "EDEDED", card = "FFFFFF", paper = "FFFFFF", ink = "000000", tint = 0.68, rim = 0.75 },
}
-- Los grises son tinta más o menos transparente, para que se lean sobre cualquier vídeo.
local SOFT, WASH, TRACK, BUFFER = 0.72, 0.1, 0.18, 0.3

-- glass.glsl difumina el vídeo debajo de estos paneles, como mucho.
local MAX_PANELS = 9

-- Todo lo que dice el reproductor, en cada idioma. Los nombres de las pistas van por el código que
-- traen, de dos letras o de tres.
local TEXTS = {
    en = {
        only_host = "Only %s can pause and skip",
        languages = { es = "Spanish", en = "English", fr = "French", de = "German", it = "Italian",
            pt = "Portuguese", ja = "Japanese", ko = "Korean", ca = "Catalan", zh = "Chinese", ru = "Russian",
            ar = "Arabic" },
        track = "Track %s",
        no_subtitles = "No subtitles",
        subtitles = "Subtitles",
        audio = "Audio language",
        mute = "Mute",
        unmute = "Unmute",
        muted = "Muted",
        percent = "%d%%",
        volume = "Volume: %d%%",
        back = "Back 5 seconds",
        forward = "Forward 5 seconds",
        fullscreen = "Full screen",
        windowed = "Exit full screen",
        titles = {
            idle = "No video yet",
            needs_file = "You still need to choose the file",
            loading = "Opening the video…",
            failed = "Couldn’t open the video",
        },
        details = {
            idle = "Add one from SyncView",
            needs_file = "Choose it in SyncView",
            failed = "SyncView shows the reason",
        },
    },
    es = {
        only_host = "Solo %s puede pausar y saltar",
        languages = { es = "Español", en = "Inglés", fr = "Francés", de = "Alemán", it = "Italiano",
            pt = "Portugués", ja = "Japonés", ko = "Coreano", ca = "Catalán", zh = "Chino", ru = "Ruso",
            ar = "Árabe" },
        track = "Pista %s",
        no_subtitles = "Sin subtítulos",
        subtitles = "Subtítulos",
        audio = "Idioma del audio",
        mute = "Silenciar",
        unmute = "Activar el sonido",
        muted = "Sin sonido",
        percent = "%d %%",
        volume = "Volumen: %d %%",
        back = "Retroceder 5 segundos",
        forward = "Avanzar 5 segundos",
        fullscreen = "Pantalla completa",
        windowed = "Salir de pantalla completa",
        titles = {
            idle = "Todavía no hay vídeo",
            needs_file = "Falta elegir el archivo",
            loading = "Abriendo el vídeo…",
            failed = "No se ha podido abrir el vídeo",
        },
        details = {
            idle = "Ponlo desde SyncView",
            needs_file = "Elígelo en SyncView",
            failed = "El motivo está en SyncView",
        },
    },
}
local SHORT_CODES = { spa = "es", eng = "en", fra = "fr", fre = "fr", deu = "de", ger = "de", ita = "it",
    por = "pt", jpn = "ja", kor = "ko", cat = "ca", chi = "zh", zho = "zh", rus = "ru", ara = "ar" }

-- Los mismos trazados que en app/src/faces.ts y app/src/Logo.svelte.
local SHAPES = {
    { "M32 8C45.8 8 57 19.2 57 33C57 46.8 45.8 58 32 58C18.2 58 7 46.8 7 33C7 19.2 18.2 8 32 8Z", 32, 32 },
    { "M32 9C50 9 56 15 56 33C56 51 50 57 32 57C14 57 8 51 8 33C8 15 14 9 32 9Z", 32, 32 },
    { "M9 30C9 17 18.7 7 32 7C45.3 7 55 17 55 30L55 54C55 58 50.5 59.5 47.5 56.5C45 54 42 54 39.7 56.5C35.5 60.5 28.5 60.5 24.3 56.5C22 54 19 54 16.5 56.5C13.5 59.5 9 58 9 54Z", 32, 29 },
    { "M9 36L9 13C9 9 13 8 15.5 10.5L22 16.5C28 14.8 36 14.8 42 16.5L48.5 10.5C51 8 55 9 55 13L55 36C55 50 46 58 32 58C18 58 9 50 9 36Z", 32, 36 },
    { "M13 41C13 35 15.5 31 16.5 28L15 13C14.5 5 25 3 27 11L29.5 23C31 22.8 33 22.8 34.5 23L37 11C39 3 49.5 5 49 13L47.5 28C48.5 31 51 35 51 41C51 52 43.5 59 32 59C20.5 59 13 52 13 41Z", 32, 40 },
    { "M9.5 36C9.5 31 10.5 27 12.5 24C5 20 7 8 16 8C20 8 22.5 10 23.8 12.8C29 11 35 11 40.2 12.8C41.5 10 44 8 48 8C57 8 59 20 51.5 24C53.5 27 54.5 31 54.5 36C54.5 49 45 58 32 58C19 58 9.5 49 9.5 36Z", 32, 34 },
    { "M32 5C36 12 55 20 55 37C55 50 45 58 32 58C19 58 9 50 9 37C9 20 28 12 32 5Z", 32, 37 },
    { "M8 16.5C8 13.28 9.72 10.31 12.5 8.7C15.29 7.1 18.72 7.1 21.51 8.71L50.01 25.21C52.79 26.82 54.5 29.79 54.5 33C54.5 36.21 52.79 39.18 50.01 40.79L21.51 57.29C18.72 58.9 15.29 58.9 12.5 57.3C9.72 55.69 8 52.72 8 49.5Z", 26, 32 },
}
local LOGO = {
    echo = "M16.85 15.1C16.85 12.41 18.31 9.93 20.66 8.63C23.02 7.32 25.9 7.4 28.18 8.83L55.18 25.73C57.34 27.08 58.65 29.45 58.65 32C58.65 34.55 57.34 36.92 55.18 38.27L28.18 55.17C25.9 56.6 23.02 56.68 20.66 55.37C18.31 54.07 16.85 51.59 16.85 48.9Z",
    hole = "M19.85 15.1C19.85 13.5 20.72 12.03 22.12 11.25C23.52 10.48 25.23 10.52 26.58 11.37L53.58 28.27C54.87 29.07 55.65 30.48 55.65 32C55.65 33.52 54.87 34.93 53.58 35.73L26.58 52.63C25.23 53.48 23.52 53.52 22.12 52.75C20.72 51.97 19.85 50.5 19.85 48.9Z",
    gap = "M2.45 15.1C2.45 11.35 4.48 7.9 7.76 6.09C11.04 4.27 15.04 4.38 18.21 6.37L45.21 23.27C48.22 25.15 50.05 28.45 50.05 32C50.05 35.55 48.22 38.85 45.21 40.73L18.21 57.63C15.04 59.62 11.04 59.73 7.76 57.91C4.48 56.1 2.45 52.65 2.45 48.9Z",
    body = "M5.35 15.1C5.35 12.41 6.81 9.93 9.16 8.63C11.52 7.32 14.4 7.4 16.68 8.83L43.68 25.73C45.84 27.08 47.15 29.45 47.15 32C47.15 34.55 45.84 36.92 43.68 38.27L16.68 55.17C14.4 56.6 11.52 56.68 9.16 55.37C6.81 54.07 5.35 51.59 5.35 48.9Z",
}

local overlay = mp.create_osd_overlay("ass-events")
local ruler = mp.create_osd_overlay("ass-events")
ruler.hidden, ruler.compute_bounds = true, true

--- Estado -----------------------------------------------------------------------------------

local room = { theme = "dark", language = "en", can_control = true, host = "", waiting = "", state = "idle",
    members = {} }
local texts = TEXTS.en
local prop = {}
local mouse = { x = -1, y = -1, inside = false, moved = 0 }
local width, height, scale = 0, 0, 1
-- Franjas negras a los lados del vídeo.
local margin = { x = 0, y = 0 }
local shown, last_frame = 0, 0
local peek_until = 0
local zones, areas, panels = {}, {}, {}
local pressed, dragging, drag_value = nil, nil, nil
local menu, menu_offset = nil, 0
local notice, bubbles = nil, {}
local events, theme, opacity, animating = {}, THEMES.dark, 1, false
local timer

local render

local function refresh()
    timer.timeout = 0.001
    timer:kill()
    timer:resume()
end

--- Dibujo -----------------------------------------------------------------------------------

local function plain(text)
    return mp.command_native({ "escape-ass", (tostring(text):gsub("%c", " ")) }) or ""
end

local function put(tags, body)
    events[#events + 1] = "{\\bord0\\shad0" .. tags .. "}" .. body
end

local function paint(color, alpha)
    return string.format("\\1c&H%s&\\1a&H%02X&", color, 255 - math.floor(255 * (alpha or 1) * opacity + 0.5))
end

local function stroke(color, size, alpha)
    return string.format("\\bord%.2f\\3c&H%s&\\3a&H%02X&", size * scale, color,
        255 - math.floor(255 * (alpha or 1) * opacity + 0.5))
end

-- Pasa un trazado de SVG a órdenes de ASS. Las coordenadas van en octavos de píxel.
local parsed = {}
local function outline(path, x, y, size)
    local steps = parsed[path]
    if not steps then
        steps = {}
        for command, numbers in path:gmatch("([MLC])([^MLCZ]*)") do
            local step = { command == "M" and "m" or command == "L" and "l" or "b" }
            for number in numbers:gmatch("%-?[%d.]+") do step[#step + 1] = tonumber(number) end
            steps[#steps + 1] = step
        end
        parsed[path] = steps
    end
    local out = {}
    for _, step in ipairs(steps) do
        out[#out + 1] = step[1]
        for i = 2, #step do
            local origin = i % 2 == 0 and x or y
            out[#out + 1] = string.format("%d", math.floor((origin + step[i] * size / 64) * 8 + 0.5))
        end
    end
    return table.concat(out, " ")
end

local function shape(path, x, y, size, tags)
    put("\\an7\\pos(0,0)\\p4" .. tags, outline(path, x, y, size) .. "{\\p0}")
end

local function box(x, y, w, h, radius, tags)
    local r = math.min(radius, w / 2, h / 2)
    local k = r * 0.4477
    local n = function(...)
        local out = {}
        for i, value in ipairs({ ... }) do
            out[i] = type(value) == "string" and value or string.format("%d", math.floor(value * 8 + 0.5))
        end
        return table.concat(out, " ")
    end
    put("\\an7\\pos(0,0)\\p4" .. tags, n(
        "m", x + r, y, "l", x + w - r, y, "b", x + w - k, y, x + w, y + k, x + w, y + r,
        "l", x + w, y + h - r, "b", x + w, y + h - k, x + w - k, y + h, x + w - r, y + h,
        "l", x + r, y + h, "b", x + k, y + h, x, y + h - k, x, y + h - r,
        "l", x, y + r, "b", x, y + k, x + k, y, x + r, y) .. "{\\p0}")
end

-- Un panel de cristal: aquí se dibuja el tinte, y glass.glsl difumina el vídeo que tiene debajo.
local function card(x, y, w, h, radius)
    x, y = math.floor(x + 0.5), math.floor(y + 0.5)
    w, h = math.floor(w + 0.5), math.floor(h + 0.5)
    panels[#panels + 1] = { x = x, y = y, w = w, h = h, radius = math.min(radius, w / 2, h / 2), seen = opacity }
    -- Sobre las franjas negras no hay nada que difuminar: ahí es casi opaco.
    local cx, cy = x + w / 2, y + h / 2
    local over_video = cx > margin.x and cx < width - margin.x and cy > margin.y and cy < height - margin.y
    -- Sobre el vídeo, la sombra la pone glass.glsl.
    if theme.shade and not prop["video-params"] then
        box(x, y + 6 * scale, w, h, radius, paint("000000", theme.shade) .. string.format("\\blur%.1f", 9 * scale))
    end
    box(x, y, w, h, radius, paint(theme.card, over_video and theme.tint or 0.94)
        .. (theme.rim and stroke("FFFFFF", 1, theme.rim) or ""))
end

local glass = ""
local function update_glass()
    local pack = function(low, high) return string.format("%.0f", math.floor(low + 0.5) + math.floor(high + 0.5) * 65536) end
    local count = prop["video-params"] and math.min(#panels, MAX_PANELS) or 0
    local options = { "panels=" .. count }
    for i = 1, count do
        local panel = panels[i]
        options[#options + 1] = "corner" .. i .. "=" .. pack(panel.x - margin.x + 8192, panel.y - margin.y + 8192)
        options[#options + 1] = "size" .. i .. "=" .. pack(panel.w, panel.h)
        options[#options + 1] = "look" .. i .. "=" .. pack(panel.radius, panel.seen * 255)
    end
    options = table.concat(options, ",")
    if options ~= glass then
        glass = options
        mp.set_property("glsl-shader-opts", options)
    end
end

local function write(x, y, align, size, font, color, text, alpha)
    put(string.format("\\an%d\\pos(%.1f,%.1f)\\q2\\fn%s\\fs%.1f%s", align, x, y, font, size * scale,
        paint(color, alpha)), text)
end

local function glyph(x, y, size, name, color, alpha)
    write(x, y, 5, size, ICONS, color, ICON[name], alpha)
end

local measured, measured_count = {}, 0
local function measure(text, size, font)
    local key = font .. size .. "\0" .. scale .. "\0" .. text
    if not measured[key] then
        if measured_count > 2000 then measured, measured_count = {}, 0 end
        ruler.res_x, ruler.res_y = 8000, 400
        ruler.data = string.format("{\\an7\\pos(0,0)\\q2\\bord0\\shad0\\fn%s\\fs%.1f}%s", font, size * scale, text)
        local bounds = ruler:update()
        measured[key] = bounds and bounds.x1 and bounds.x1 - bounds.x0 or 0
        measured_count = measured_count + 1
    end
    return measured[key]
end

local function characters(text)
    local list = {}
    for character in text:gmatch("[%z\1-\127\194-\244][\128-\191]*") do list[#list + 1] = character end
    return list
end

-- Recorta con puntos suspensivos lo que no cabe.
local function fit(text, size, font, limit)
    if measure(plain(text), size, font) <= limit then return plain(text) end
    local list = characters(text)
    local low, high = 0, #list
    while low < high do
        local middle = math.ceil((low + high) / 2)
        local try = plain(table.concat(list, "", 1, middle)) .. "…"
        if measure(try, size, font) <= limit then low = middle else high = middle - 1 end
    end
    return plain(table.concat(list, "", 1, low)) .. "…"
end

local function wrap(text, size, font, limit, rows)
    local lines, line = {}, ""
    for word in text:gmatch("%S+") do
        local try = line == "" and word or line .. " " .. word
        if line ~= "" and measure(plain(try), size, font) > limit then
            lines[#lines + 1] = line
            line = word
        else
            line = try
        end
    end
    lines[#lines + 1] = line
    if #lines > rows then
        lines[rows] = table.concat(lines, " ", rows)
        for i = #lines, rows + 1, -1 do lines[i] = nil end
    end
    for i, value in ipairs(lines) do lines[i] = fit(value, size, font, limit) end
    return lines
end

--- Caras ------------------------------------------------------------------------------------

local function pill(cx, cy, w, h, color)
    box(cx - w / 2, cy - h / 2, w, h, w / 2, paint(color))
end

-- Una línea se dibuja como un trazado de ida y vuelta, sin área, con borde redondo.
local function line(path, x, y, size, color, thickness)
    shape(path, x, y, size, paint(color) .. stroke(color, thickness * size / 64 / 2 / scale))
end

local function face(name, mood, x, y, size, back)
    local seed = 7
    for i = 1, #name do seed = (seed * 31 + name:byte(i)) % 65521 end
    local body = SHAPES[seed % #SHAPES + 1]
    local hollow = math.floor(seed / #SHAPES) % 2 == 1
    local u = size / 64
    local eyes = hollow and theme.ink or theme.paper
    local before = opacity
    if mood == "asleep" then opacity = opacity * 0.4 end
    if hollow then
        shape(body[1], x, y, size, paint(back) .. stroke(theme.ink, 2 * u / scale))
    else
        shape(body[1], x, y, size, paint(theme.ink))
    end
    local shift = 0
    if mood == "waiting" then
        shift = 4 * math.sin(mp.get_time() * 3.5)
        animating = true
    end
    for _, dx in ipairs({ -7, 7 }) do
        local ex, ey = body[2] + dx + shift, body[3]
        if mood == "happy" then
            line(string.format("M%.1f %.1fL%.1f %.1fL%.1f %.1fL%.1f %.1f", ex - 3.5, ey + 2.5, ex, ey - 2.7,
                ex + 3.5, ey + 2.5, ex, ey - 2.7), x, y, size, eyes, 3.5)
        elseif mood == "asleep" then
            line(string.format("M%.1f %.1fL%.1f %.1fL%.1f %.1f", ex - 4, ey + 1, ex + 4, ey + 1, ex - 4, ey + 1),
                x, y, size, eyes, 3.5)
        elseif mood == "upset" then
            for _, dy in ipairs({ -3.5, 3.5 }) do
                line(string.format("M%.1f %.1fL%.1f %.1fL%.1f %.1f", ex - 3.5, ey + dy, ex + 3.5, ey - dy,
                    ex - 3.5, ey + dy), x, y, size, eyes, 3.5)
            end
        else
            pill(x + ex * u, y + ey * u, 6 * u, 11 * u, eyes)
        end
    end
    opacity = before
end

-- `back` es el color de los ojos. El eco se recorta de verdad, para que se vea lo que hay detrás.
local function mascot(x, y, size, back, busy)
    local late = 0
    if busy then
        late = 9 * (0.5 - 0.5 * math.cos(mp.get_time() * 4.5)) * size / 64
        animating = true
    end
    local cut = outline(LOGO.hole, x + late, y, size) .. " " .. outline(LOGO.gap, x, y, size)
    shape(LOGO.echo, x + late, y, size, paint(theme.ink) .. "\\iclip(4," .. cut .. ")")
    shape(LOGO.body, x, y, size, paint(theme.ink))
    local u, open = size / 64, mp.get_time() % 5 > 4.85 and 0.12 or 1
    for _, ex in ipairs({ 15.1, 27.7 }) do
        pill(x + ex * u, y + 32 * u, 5.4 * u, 10 * open * u, back)
    end
end

--- Órdenes ----------------------------------------------------------------------------------

local function say(text, seconds)
    notice = { text = text, born = mp.get_time(), till = mp.get_time() + (seconds or NOTICE_TIME) }
    refresh()
end

-- Pausar y saltar afecta a toda la sala: sin permiso, se explica en vez de no hacer nada.
local function controlled(action)
    return function(...)
        if room.can_control then
            action(...)
        else
            say(texts.only_host:format(room.host))
        end
    end
end

local toggle = controlled(function() mp.commandv("cycle", "pause") end)
local jump_back = controlled(function() mp.commandv("seek", -JUMP, "relative+exact") end)
local jump_forward = controlled(function() mp.commandv("seek", JUMP, "relative+exact") end)

local function track_name(track, technical)
    local code = track.lang and track.lang:match("^%a+")
    code = code and code:lower()
    local language = code and (texts.languages[SHORT_CODES[code] or code] or track.lang)
    if language and track.title and not technical then return language .. ": " .. track.title end
    return language or track.title or texts.track:format(track.id)
end

-- Pistas que se pueden elegir. yt-dlp da cada calidad de audio como una pista, con un título
-- técnico: de esas solo interesa una por idioma.
local tracks = { sub = {}, audio = {} }

local function sort_tracks(list)
    tracks = { sub = {}, audio = {} }
    local by_language = {}
    local technical = (mp.get_property("stream-open-filename") or ""):find("^edl:") ~= nil
    for _, track in ipairs(list or {}) do
        local choices = tracks[track.type]
        if choices and not track.albumart then
            local place = #choices + 1
            if technical and track.type == "audio" then
                local language = track.lang or ""
                place = by_language[language] or place
                by_language[language] = place
            end
            if not choices[place] or track.selected then
                choices[place] = { id = track.id, selected = track.selected, name = track_name(track, technical) }
            end
        end
    end
end

local function open_menu(kind)
    if menu and menu.kind == kind then
        menu = nil
        return
    end
    local rows = {}
    local property = kind == "sub" and "sid" or "aid"
    if kind == "sub" then
        rows[1] = { text = texts.no_subtitles, value = "no", chosen = true }
    end
    for _, track in ipairs(tracks[kind]) do
        rows[#rows + 1] = { text = track.name, value = track.id, chosen = track.selected }
        if track.selected and kind == "sub" then rows[1].chosen = false end
    end
    menu, menu_offset = { kind = kind, rows = rows, property = property }, 0
end

--- Piezas -----------------------------------------------------------------------------------

local function inside(zone, x, y)
    return x >= zone.x and x < zone.x + zone.w and y >= zone.y and y < zone.y + zone.h
end

-- Registra una zona que responde al ratón y dice si está encima.
local function zone(id, x, y, w, h, actions)
    local new = { id = id, x = x, y = y, w = w, h = h }
    for key, value in pairs(actions) do new[key] = value end
    zones[#zones + 1] = new
    return dragging == id or (not dragging and mouse.inside and inside(new, mouse.x, mouse.y))
end

local function hint(x, y, text)
    local w = measure(plain(text), 13, BOLD) + 20 * scale
    local left = math.max(16 * scale, math.min(x - w / 2, width - 16 * scale - w))
    box(left, y - 28 * scale, w, 26 * scale, 13 * scale, paint(theme.ink) .. stroke(theme.card, 1.5))
    write(left + w / 2, y - 15 * scale, 5, 13, BOLD, theme.paper, plain(text))
end

-- Altura desde la que los subtítulos quedan por encima de los controles.
local subtitle_floor

local hints
local function button(id, x, y, icon, label, click, options)
    options = options or {}
    local size = (options.size or 36) * scale
    local over = zone(id, x - size / 2, y - size / 2, size, size, { click = click })
    local alpha = options.dim and 0.4 or 1
    if over or options.active then
        box(x - size / 2, y - size / 2, size, size, size / 2, paint(theme.ink, WASH))
    end
    if icon then glyph(x, y, options.icon or 20, icon, theme.ink, alpha) end
    if over and label then hints = function() hint(x, options.above or (y - size / 2 - 4 * scale), label) end end
    return over
end

local function clock(seconds)
    local total = math.max(0, math.floor(seconds or 0))
    local h, m, s = math.floor(total / 3600), math.floor(total / 60) % 60, total % 60
    if h > 0 then return string.format("%d:%02d:%02d", h, m, s) end
    return string.format("%d:%02d", m, s)
end

local function timeline(x, y, w, above)
    local duration = prop["duration"]
    local position = prop["time-pos"] or 0
    local enabled = room.can_control and duration and duration > 0
    local at = function(px) return math.max(0, math.min(1, (px - x) / w)) end
    local over = zone("timeline", x, y - 12 * scale, w, 24 * scale, enabled and {
        drag = function(px) drag_value = at(px) end,
        drop = function(px) mp.commandv("seek", at(px) * duration, "absolute+exact") end,
    } or { click = controlled(function() end) })
    local thick = ((over and enabled) and 8 or 5) * scale
    local top = y - thick / 2
    box(x, top, w, thick, thick / 2, paint(theme.ink, TRACK))
    if not duration or duration <= 0 then return end

    local cache = prop["demuxer-cache-state"]
    for _, range in ipairs(cache and cache["seekable-ranges"] or {}) do
        local from, to = range.start / duration, range["end"] / duration
        from, to = math.max(0, math.min(1, from)), math.max(0, math.min(1, to))
        if (to - from) * w > thick then
            box(x + from * w, top, (to - from) * w, thick, thick / 2, paint(theme.ink, BUFFER))
        end
    end
    local done = dragging == "timeline" and drag_value or math.max(0, math.min(1, position / duration))
    local thumb = (over and enabled and 9 or 7) * scale
    local dot = x + thumb + done * (w - 2 * thumb)
    if dot - thumb - x > thick then box(x, top, dot - x, thick, thick / 2, paint(theme.ink)) end
    for _, chapter in ipairs(prop["chapter-list"] or {}) do
        if chapter.time > 1 and chapter.time < duration - 1 then
            box(x + chapter.time / duration * w - scale, top, 2 * scale, thick, 0, paint(theme.card))
        end
    end
    if enabled then
        box(dot - thumb, y - thumb, 2 * thumb, 2 * thumb, thumb, paint(theme.ink) .. stroke(theme.card, 2))
        if over then
            local pointed = dragging == "timeline" and drag_value or at(mouse.x)
            hints = function() hint(x + pointed * w, above, clock(pointed * duration)) end
        end
    end
end

local function volume(x, y, with_slider, above)
    local level, muted = prop["volume"] or 100, prop["mute"]
    local icon = (muted or level <= 0) and "muted" or level < 50 and "quiet" or "volume"
    button("mute", x, y, icon, muted and texts.unmute or texts.mute,
        function() mp.commandv("cycle", "mute") end, { above = above })
    if not with_slider then return end
    local left, w = x + 26 * scale, 76 * scale
    local set = function(px)
        mp.set_property_number("volume", math.floor(math.max(0, math.min(1, (px - left) / w)) * 100 + 0.5))
        mp.set_property_bool("mute", false)
    end
    local over = zone("volume", left - 6 * scale, y - 14 * scale, w + 12 * scale, 28 * scale, { drag = set, drop = set })
    local done = muted and 0 or math.max(0, math.min(1, level / 100))
    local thick = 4 * scale
    box(left, y - thick / 2, w, thick, thick / 2, paint(theme.ink, TRACK))
    if done > 0 then box(left, y - thick / 2, math.max(thick, done * w), thick, thick / 2, paint(theme.ink)) end
    if over then
        local r = 6 * scale
        box(left + done * w - r, y - r, 2 * r, 2 * r, r, paint(theme.ink) .. stroke(theme.card, 2))
        hints = function() hint(left + done * w, above, texts.percent:format(muted and 0 or level)) end
    end
end

local function people(right, y, above)
    local size, step = 28 * scale, 32 * scale
    local count = math.min(#room.members, MAX_FACES)
    local extra = #room.members - count
    local x = right - count * step
    if extra > 0 then
        write(right, y, 6, 13, BOLD, theme.ink, "+" .. extra, SOFT)
        x = x - 24 * scale
    end
    for i = 1, count do
        local member = room.members[i]
        local left = x + (i - 1) * step
        face(member.name, member.mood, left, y - size / 2, size, theme.card)
        if zone("member" .. i, left, y - size / 2, size, size, {}) then
            hints = function() hint(left + size / 2, above, member.name) end
        end
    end
    return x
end

local function dock()
    local s = scale
    local w = math.min(width - 32 * s, 880 * s)
    local h = 100 * s
    local x, y = (width - w) / 2, height - h - 16 * s + (1 - shown) * 12 * s
    local above = y - 6 * s
    areas.dock = { x, y, x + w, y + h }
    subtitle_floor = y
    card(x, y, w, h, 28 * s)

    local long = (prop["duration"] or 0) >= 3600
    local time_width = (long and 62 or 46) * s
    local row = y + 27 * s
    local position = dragging == "timeline" and drag_value * (prop["duration"] or 0) or prop["time-pos"]
    write(x + 24 * s, row, 4, 14, BOLD, theme.ink, clock(position))
    write(x + w - 24 * s, row, 6, 14, REGULAR, theme.ink, prop["duration"] and clock(prop["duration"]) or "-:--", SOFT)
    timeline(x + 24 * s + time_width, row, w - 48 * s - 2 * time_width, above)

    row = y + 66 * s
    local middle = x + w / 2
    local dim = not room.can_control
    local over = zone("play", middle - 23 * s, row - 23 * s, 46 * s, 46 * s, { click = toggle })
    local r = (over and 24 or 23) * s
    box(middle - r, row - r, 2 * r, 2 * r, r, paint(theme.ink, dim and 0.4 or 1))
    if prop["pause"] or prop["eof-reached"] then
        shape("M8 5.2L8 18.8L19 12Z", middle - 11 * s, row - 11 * s, 58.6 * s, paint(theme.paper) .. stroke(theme.paper, 1.3))
    else
        for _, dx in ipairs({ -7, 2.5 }) do
            box(middle + dx * s, row - 8 * s, 4.5 * s, 16 * s, 1.75 * s, paint(theme.paper))
        end
    end
    for _, side in ipairs({ { -1, "back", jump_back, texts.back }, { 1, "forward", jump_forward, texts.forward } }) do
        local cx = middle + side[1] * 50 * s
        button(side[2], cx, row, side[2], side[4], side[3], { size = 40, icon = 26, dim = dim, above = above })
        write(cx, row + 0.5 * s, 5, 10, BOLD, theme.ink, tostring(JUMP), dim and 0.4 or 1)
    end

    volume(x + 34 * s, row, w > 560 * s, above)

    local right = x + w - 34 * s
    local full = prop["fullscreen"]
    button("fullscreen", right, row, full and "minimize" or "maximize",
        full and texts.windowed or texts.fullscreen,
        function() mp.commandv("cycle", "fullscreen") end, { above = above })
    menu = menu and #tracks[menu.kind] > 0 and menu or nil
    for _, kind in ipairs({ "sub", "audio" }) do
        if #tracks[kind] > (kind == "audio" and 1 or 0) then
            right = right - 40 * s
            local open = menu and menu.kind == kind
            button(kind, right, row, kind == "sub" and "captions" or "audio",
                not open and (kind == "sub" and texts.subtitles or texts.audio) or nil,
                function() open_menu(kind) end, { active = open, above = above })
            if open then menu.x = right end
        end
    end
    if w > 640 * s and #room.members > 0 then people(right - 28 * s, row, above) end

    if menu then
        local rows = math.min(#menu.rows, MAX_MENU_ROWS)
        menu_offset = math.max(0, math.min(menu_offset, #menu.rows - rows))
        local mw, mh = 260 * s, rows * 36 * s + 16 * s
        local mx = math.max(x, math.min(menu.x - mw / 2, x + w - mw))
        local my = y - mh - 8 * s
        -- Ocupa toda la ventana: pulsar fuera lo cierra.
        areas.menu = { 0, 0, width, height }
        subtitle_floor = my
        card(mx, my, mw, mh, 22 * s)
        for i = 1, rows do
            local item = menu.rows[i + menu_offset]
            local top = my + 8 * s + (i - 1) * 36 * s
            local property = menu.property
            if zone("item" .. i, mx + 8 * s, top, mw - 16 * s, 36 * s, {
                click = function()
                    mp.set_property(property, tostring(item.value))
                    menu = nil
                end,
            }) then
                box(mx + 8 * s, top, mw - 16 * s, 36 * s, 16 * s, paint(theme.ink, WASH))
            end
            write(mx + 22 * s, top + 18 * s, 4, 15, item.chosen and BOLD or REGULAR, theme.ink,
                fit(item.text, 15, item.chosen and BOLD or REGULAR, mw - 72 * s))
            if item.chosen then glyph(mx + mw - 28 * s, top + 18 * s, 16, "check", theme.ink) end
        end
    end
end

local function top_bar()
    local s = scale
    local y = 16 * s - (1 - shown) * 12 * s
    local limit = width - 32 * s
    if not prop["fullscreen"] then
        local w = 3 * 36 * s + 8 * s
        local x = width - 16 * s - w
        areas.window = { x, y, x + w, y + 40 * s }
        card(x, y, w, 40 * s, 20 * s)
        local buttons = {
            { "minus", function() mp.set_property_bool("window-minimized", true) end },
            { prop["window-maximized"] and "copy" or "square", function() mp.commandv("cycle", "window-maximized") end },
            { "close", function() mp.commandv("quit") end },
        }
        for i, item in ipairs(buttons) do
            button("window" .. i, x + 4 * s + (i - 0.5) * 36 * s, y + 20 * s, item[1], nil, item[2],
                { size = 32, icon = i == 2 and 14 or 18 })
        end
        limit = limit - w - 12 * s
    end
    local title = prop["media-title"]
    if title and prop["time-pos"] and limit > 160 * s then
        local text = fit(title, 15, BOLD, math.min(limit, 640 * s) - 62 * s)
        local w = measure(text, 15, BOLD) + 62 * s
        card(16 * s, y, w, 40 * s, 20 * s)
        mascot(26 * s, y + 9 * s, 22 * s, theme.card)
        write(56 * s, y + 20 * s, 4, 15, BOLD, theme.ink, text)
    end
end

local function chat(now)
    local s = scale
    local bottom = height - 24 * s - (prop["time-pos"] and shown * 112 * s or 0)
    for i = #bubbles, 1, -1 do
        local bubble = bubbles[i]
        local left = bubble.till - now
        if left <= 0 then
            table.remove(bubbles, i)
        else
            local age = math.min(1, (now - bubble.born) / 0.2)
            opacity = math.min(1, left / 0.3) * age
            if opacity < 1 then animating = true end
            local lines = wrap(bubble.text, 16, REGULAR, math.min(340 * s, width - 100 * s), 4)
            local name = fit(bubble.name, 13, BOLD, 300 * s)
            local w = measure(name, 13, BOLD)
            for _, value in ipairs(lines) do w = math.max(w, measure(value, 16, REGULAR)) end
            w = w + 68 * s
            local h = (#lines * 21 + 40) * s
            local x, y = 16 * s, bottom - h + (1 - age) * 10 * s
            card(x, y, w, h, 22 * s)
            face(bubble.name, "calm", x + 12 * s, y + 12 * s, 30 * s, theme.card)
            write(x + 52 * s, y + 20 * s, 4, 13, BOLD, theme.ink, name, SOFT)
            for row, value in ipairs(lines) do
                write(x + 52 * s, y + (20 + row * 21) * s, 4, 16, REGULAR, theme.ink, value)
            end
            bottom = bottom - h - 8 * s
        end
    end
    opacity = 1
end

local function announcement(now)
    local s = scale
    local text, busy, fade = nil, false, 1
    if notice and notice.till > now then
        text = notice.text
        fade = math.min(1, (notice.till - now) / 0.3, (now - notice.born) / 0.15 + 0.05)
        if fade < 1 then animating = true end
    elseif room.waiting ~= "" and prop["video-params"] then
        text, busy = room.waiting, true
    end
    if not text then return end
    opacity = fade
    local label = fit(text, 15, BOLD, width - 100 * s)
    local w = measure(label, 15, BOLD) + (busy and 66 or 36) * s
    local x, y = (width - w) / 2, (16 + shown * 48) * s
    card(x, y, w, 38 * s, 19 * s)
    if busy then mascot(x + 14 * s, y + 8 * s, 22 * s, theme.card, true) end
    write(x + w - 18 * s, y + 19 * s, 6, 15, BOLD, theme.ink, label)
    opacity = 1
end

-- Sin imagen que enseñar, la ventana es del color del modo y la ocupa la mascota.
local function curtain()
    local s = scale
    if prop["video-params"] then
        if room.state == "loading" and room.waiting == "" then
            local r = 44 * s
            card(width / 2 - r, height / 2 - r, 2 * r, 2 * r, r)
            mascot(width / 2 - 24 * s, height / 2 - 26 * s, 52 * s, theme.card, true)
        end
        return
    end
    box(0, 0, width, height, 0, paint(theme.page))
    local size = math.min(128 * s, height * 0.3)
    local sound_only = prop["time-pos"] and room.state ~= "loading"
    local y = height / 2 - size * 0.8
    mascot((width - size) / 2, y, size, theme.page, room.state == "loading")
    local title = not sound_only and texts.titles[room.state] or prop["media-title"] or texts.titles.loading
    write(width / 2, y + size + 28 * s, 5, 26, BOLD, theme.ink, fit(title, 26, BOLD, width - 64 * s))
    local detail = not sound_only and texts.details[room.state]
    if detail then write(width / 2, y + size + 58 * s, 5, 16, REGULAR, theme.ink, detail, SOFT) end
end

--- Bucle ------------------------------------------------------------------------------------

-- mpv solo pasa el ratón al guion dentro de estas zonas; fuera, sirve para mover la ventana.
local active = { dock = false, menu = false, window = false }
local sub_position = 100

local function update_area(name, area)
    if area then
        mp.set_mouse_area(math.floor(area[1]), math.floor(area[2]), math.ceil(area[3]), math.ceil(area[4]), name)
    end
    local on = area ~= nil
    if on == active[name] then return end
    active[name] = on
    if on then mp.enable_key_bindings(name) else mp.disable_key_bindings(name) end
end

local function over_controls()
    for name, on in pairs(active) do
        local area = on and areas[name]
        if area and mouse.x >= area[1] and mouse.x < area[3] and mouse.y >= area[2] and mouse.y < area[4] then
            return true
        end
    end
    return false
end

function render()
    timer:kill()
    if width <= 0 or height <= 0 then return end
    local now = mp.get_time()
    local wanted = dragging ~= nil or now < peek_until
        or (mouse.inside and (now - mouse.moved < HIDE_AFTER or over_controls() or menu ~= nil))
    if not wanted then menu = nil end
    local step = math.min(now - last_frame, 0.05) / FADE
    last_frame = now
    shown = wanted and math.min(1, shown + step) or math.max(0, shown - step)

    events, zones, areas, panels, hints, subtitle_floor = {}, {}, {}, {}, nil, nil
    theme = THEMES[room.theme] or THEMES.dark
    animating = shown < 1 and (wanted or shown > 0)
    opacity = 1
    curtain()
    chat(now)
    announcement(now)
    if shown > 0 then
        opacity = shown
        top_bar()
        if prop["time-pos"] then dock() end
        if hints and wanted then hints() end
        opacity = 1
    end
    for name in pairs(active) do update_area(name, wanted and areas[name] or nil) end
    -- Los subtítulos suben para que los controles no los tapen.
    local raised = wanted and subtitle_floor and subtitle_floor / height * 100 or 100
    if math.abs(raised - sub_position) > 1 then
        sub_position = raised
        mp.set_property_number("sub-pos", raised)
    end

    overlay.res_x, overlay.res_y = width, height
    overlay.data = table.concat(events, "\n")
    overlay.z = 1000
    overlay:update()
    update_glass()

    if animating then
        timer.timeout = 0.02
    elseif shown > 0 or #bubbles > 0 or notice and notice.till > now or not prop["video-params"] then
        timer.timeout = 0.1
    else
        return
    end
    timer:resume()
end

timer = mp.add_periodic_timer(1, function() render() end, true)

local function zone_at(x, y)
    for i = #zones, 1, -1 do
        if inside(zones[i], x, y) then return zones[i] end
    end
end

local function find(id)
    for _, candidate in ipairs(zones) do
        if candidate.id == id then return candidate end
    end
end

local function press()
    local target = zone_at(mouse.x, mouse.y)
    pressed = target and target.id
    if menu and pressed ~= menu.kind and not (pressed and pressed:find("^item")) then menu = nil end
    if target and target.drag then
        dragging = target.id
        target.drag(mouse.x)
    end
    refresh()
end

local function release()
    local target = pressed and find(pressed)
    if dragging then
        dragging = nil
        if target and target.drop then target.drop(mouse.x) end
    elseif target and target.click and inside(target, mouse.x, mouse.y) then
        target.click()
    end
    pressed, drag_value = nil, nil
    refresh()
end

local function wheel(direction)
    return function()
        if menu then
            menu_offset = menu_offset - direction
        else
            mp.commandv("add", "volume", direction * 5)
        end
        refresh()
    end
end

for name in pairs(active) do
    mp.set_key_bindings({
        { "mbtn_left", release, press },
        { "mbtn_left_dbl", "ignore" },
        { "mbtn_right", "ignore" },
        { "wheel_up", wheel(1) },
        { "wheel_down", wheel(-1) },
    }, name, "force")
end

-- El menú de mpv está en inglés y con otros colores.
mp.add_key_binding("MBTN_RIGHT", "no-menu", function() end)

--- Sucesos ----------------------------------------------------------------------------------

mp.observe_property("mouse-pos", "native", function(_, position)
    if not position then return end
    local moved = math.abs(position.x - mouse.x) + math.abs(position.y - mouse.y) > 1
    mouse.x, mouse.y, mouse.inside = position.x, position.y, position.hover
    if moved and position.hover then mouse.moved = mp.get_time() end
    if dragging then
        local target = find(dragging)
        if target and target.drag then target.drag(mouse.x) end
    end
    refresh()
end)

mp.observe_property("osd-dimensions", "native", function(_, size)
    width, height = size and size.w or 0, size and size.h or 0
    margin = { x = size and size.ml or 0, y = size and size.mt or 0 }
    local density = mp.get_property_number("display-hidpi-scale", 1)
    scale = density * math.max(1, math.min(1.5, height / density / 900))
    refresh()
end)

local function keep(name, kind, changed)
    mp.observe_property(name, kind, function(_, value)
        local before = prop[name]
        prop[name] = value
        if changed then changed(value, before) end
        if shown > 0 or name == "video-params" then refresh() end
    end)
end

for _, name in ipairs({ "pause", "fullscreen", "window-maximized", "eof-reached" }) do keep(name, "bool") end
for _, name in ipairs({ "video-params", "chapter-list", "demuxer-cache-state" }) do keep(name, "native") end
keep("track-list", "native", sort_tracks)
keep("duration", "number")
keep("media-title", "string")

-- La posición cambia en cada fotograma: se guarda sin redibujar, que ya lo hace el temporizador.
mp.observe_property("time-pos", "number", function(_, value)
    local appeared = (value == nil) ~= (prop["time-pos"] == nil)
    prop["time-pos"] = value
    if appeared then refresh() end
end)

local function volume_changed(_, before)
    if before == nil or shown > 0 then return end
    say(prop["mute"] and texts.muted or texts.volume:format(prop["volume"] or 0), 1.2)
end
keep("volume", "number", volume_changed)
keep("mute", "bool", volume_changed)

mp.register_event("seek", function()
    peek_until = mp.get_time() + 1.5
    refresh()
end)

mp.observe_property("user-data/syncview", "native", function(_, value)
    if type(value) ~= "table" then return end
    for key, default in pairs(room) do
        if type(value[key]) == type(default) then room[key] = value[key] end
    end
    local chosen = TEXTS[room.language] or TEXTS.en
    if chosen ~= texts then
        texts = chosen
        -- Lo que ya estaba escrito en el otro idioma.
        notice, menu = nil, nil
        sort_tracks(prop["track-list"])
    end
    refresh()
end)

mp.register_script_message("notice", function(text) say(text) end)

mp.register_script_message("chat", function(name, text)
    local now = mp.get_time()
    bubbles[#bubbles + 1] = { name = name, text = text, born = now, till = now + CHAT_TIME }
    if #bubbles > MAX_BUBBLES then table.remove(bubbles, 1) end
    refresh()
end)
