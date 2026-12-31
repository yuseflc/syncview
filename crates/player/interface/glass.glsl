// El cristal de los paneles: difumina el vídeo justo debajo de cada uno. El guion syncview.lua dice
// dónde están con `glsl-shader-opts`; sin paneles a la vista no se ejecuta ningún paso.
//
// Cada panel son tres enteros con dos medidas de 16 bits, en píxeles: esquina (más 8192, porque
// puede caer fuera del vídeo), tamaño, y radio con opacidad (de 0 a 255).

//!PARAM panels
//!TYPE DYNAMIC int
//!MINIMUM 0
//!MAXIMUM 9
0

//!PARAM corner1
//!TYPE DYNAMIC uint
0

//!PARAM size1
//!TYPE DYNAMIC uint
0

//!PARAM look1
//!TYPE DYNAMIC uint
0

//!PARAM corner2
//!TYPE DYNAMIC uint
0

//!PARAM size2
//!TYPE DYNAMIC uint
0

//!PARAM look2
//!TYPE DYNAMIC uint
0

//!PARAM corner3
//!TYPE DYNAMIC uint
0

//!PARAM size3
//!TYPE DYNAMIC uint
0

//!PARAM look3
//!TYPE DYNAMIC uint
0

//!PARAM corner4
//!TYPE DYNAMIC uint
0

//!PARAM size4
//!TYPE DYNAMIC uint
0

//!PARAM look4
//!TYPE DYNAMIC uint
0

//!PARAM corner5
//!TYPE DYNAMIC uint
0

//!PARAM size5
//!TYPE DYNAMIC uint
0

//!PARAM look5
//!TYPE DYNAMIC uint
0

//!PARAM corner6
//!TYPE DYNAMIC uint
0

//!PARAM size6
//!TYPE DYNAMIC uint
0

//!PARAM look6
//!TYPE DYNAMIC uint
0

//!PARAM corner7
//!TYPE DYNAMIC uint
0

//!PARAM size7
//!TYPE DYNAMIC uint
0

//!PARAM look7
//!TYPE DYNAMIC uint
0

//!PARAM corner8
//!TYPE DYNAMIC uint
0

//!PARAM size8
//!TYPE DYNAMIC uint
0

//!PARAM look8
//!TYPE DYNAMIC uint
0

//!PARAM corner9
//!TYPE DYNAMIC uint
0

//!PARAM size9
//!TYPE DYNAMIC uint
0

//!PARAM look9
//!TYPE DYNAMIC uint
0

//!HOOK OUTPUT
//!BIND HOOKED
//!SAVE SMALL
//!WIDTH HOOKED.w HOOKED.h / 180 *
//!HEIGHT 180
//!COMPONENTS 3
//!WHEN panels 0 >
//!DESC cristal: reducir
vec4 hook() {
    vec2 cell = 1.0 / vec2(180.0 * HOOKED_size.x / HOOKED_size.y, 180.0);
    vec3 sum = vec3(0.0);
    for (int y = 0; y < 4; y++)
        for (int x = 0; x < 4; x++)
            sum += HOOKED_tex(HOOKED_pos + (vec2(x, y) - 1.5) / 4.0 * cell).rgb;
    return vec4(sum / 16.0, 1.0);
}

//!HOOK OUTPUT
//!BIND SMALL
//!SAVE MIST
//!WIDTH SMALL.w 2 /
//!HEIGHT SMALL.h 2 /
//!COMPONENTS 3
//!WHEN panels 0 >
//!DESC cristal: difuminar a lo ancho
vec4 hook() {
    vec4 sum = vec4(0.0);
    for (int i = -8; i <= 8; i++)
        sum += vec4(SMALL_texOff(vec2(1.5 * float(i), 0.0)).rgb, 1.0) * exp(-float(i * i) / 24.0);
    return vec4(sum.rgb / sum.a, 1.0);
}

//!HOOK OUTPUT
//!BIND MIST
//!SAVE MIST
//!COMPONENTS 3
//!WHEN panels 0 >
//!DESC cristal: difuminar a lo alto
vec4 hook() {
    vec4 sum = vec4(0.0);
    for (int i = -6; i <= 6; i++)
        sum += vec4(MIST_texOff(vec2(0.0, float(i))).rgb, 1.0) * exp(-float(i * i) / 13.5);
    return vec4(sum.rgb / sum.a, 1.0);
}

//!HOOK OUTPUT
//!BIND HOOKED
//!BIND MIST
//!WHEN panels 0 >
//!DESC cristal: paneles
// Ampliación suave: sin ella se verían los píxeles de la copia pequeña.
vec3 mist(vec2 pos) {
    vec2 at = pos * MIST_size - 0.5;
    vec2 base = floor(at), f = at - base;
    vec2 w0 = (1.0 - f) * (1.0 - f) * (1.0 - f) / 6.0;
    vec2 w1 = (4.0 - 6.0 * f * f + 3.0 * f * f * f) / 6.0;
    vec2 w3 = f * f * f / 6.0;
    vec2 w2 = 1.0 - w0 - w1 - w3;
    vec2 g0 = w0 + w1, g1 = w2 + w3;
    vec2 a = (base - 0.5 + w1 / g0) * MIST_pt, b = (base + 1.5 + w3 / g1) * MIST_pt;
    return (MIST_tex(a).rgb * g0.x + MIST_tex(vec2(b.x, a.y)).rgb * g1.x) * g0.y
         + (MIST_tex(vec2(a.x, b.y)).rgb * g0.x + MIST_tex(b).rgb * g1.x) * g1.y;
}

vec2 halves(uint both) {
    return vec2(float(both & 65535u), float(both >> 16));
}

// Distancia al borde de un rectángulo redondeado: negativa por dentro.
float edge(vec2 p, vec2 corner, vec2 size, float radius) {
    vec2 q = abs(p - corner - size * 0.5) - size * 0.5 + radius;
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - radius;
}

vec4 hook() {
    uint corners[9] = uint[9](corner1, corner2, corner3, corner4, corner5, corner6, corner7, corner8, corner9);
    uint sizes[9] = uint[9](size1, size2, size3, size4, size5, size6, size7, size8, size9);
    uint looks[9] = uint[9](look1, look2, look3, look4, look5, look6, look7, look8, look9);
    vec4 color = HOOKED_tex(HOOKED_pos);
    vec2 p = HOOKED_pos * HOOKED_size;
    float glass = 0.0, shade = 0.0;
    for (int i = 0; i < panels; i++) {
        vec2 look = halves(looks[i]);
        float d = edge(p, halves(corners[i]) - 8192.0, halves(sizes[i]), look.x);
        float seen = look.y / 255.0;
        glass = max(glass, seen * clamp(0.5 - d, 0.0, 1.0));
        shade = max(shade, seen * exp(-max(d, 0.0) * 80.0 / HOOKED_size.y));
    }
    color.rgb *= 1.0 - 0.22 * shade * (1.0 - glass);
    if (glass > 0.0) color.rgb = mix(color.rgb, mist(HOOKED_pos), glass);
    return color;
}
