// Um triângulo que cobre a área do contador e copia a imagem que o app mandou.
ByteAddressBuffer picture : register(t0);

cbuffer Place : register(b0) {
    uint2 origin;
    // Largura nos 16 bits de baixo, altura nos de cima.
    uint size;
    // Como a tela espera as cores: 0 comum, 1 linear, 2 HDR em scRGB, 3 HDR10.
    uint space;
};

float4 vertex(uint index : SV_VertexID) : SV_Position {
    float2 corner = float2((index << 1) & 2, index & 2);
    return float4(corner * float2(2, -2) + float2(-1, 1), 0, 1);
}

float3 to_linear(float3 color) {
    return color <= 0.04045 ? color / 12.92 : pow(abs(color + 0.055) / 1.055, 2.4);
}

// O branco da interface em um monitor HDR.
static const float WHITE = 203;

float3 to_hdr10(float3 color) {
    const float3x3 wide = { 0.6274, 0.3293, 0.0433, 0.0691, 0.9195, 0.0114, 0.0164, 0.0880, 0.8956 };
    float3 light = pow(abs(mul(wide, color)) * WHITE / 10000, 0.1593017578125);
    return pow((0.8359375 + 18.8515625 * light) / (1 + 18.6875 * light), 78.84375);
}

float4 pixel(float4 position : SV_Position) : SV_Target {
    uint2 whole = uint2(size & 0xffff, size >> 16);
    // A placa calcula em blocos de 2x2, que na borda incluem pontos de fora da imagem. O DirectX 12 não confere limites
    // aqui: sem prender a conta, essa leitura cai fora da memória e trava a placa.
    uint2 spot = uint2(clamp(int2(position.xy) - int2(origin), int2(0, 0), int2(whole) - 1));
    uint value = picture.Load((spot.y * whole.x + spot.x) * 4);
    float4 color = float4(value & 255, (value >> 8) & 255, (value >> 16) & 255, value >> 24) / 255;
    if (space == 0) return color;
    float3 plain = to_linear(saturate(color.rgb / max(color.a, 0.001)));
    if (space == 2) plain *= WHITE / 80;
    if (space == 3) plain = to_hdr10(plain);
    return float4(plain * color.a, color.a);
}
