cbuffer C : register(b0) { float4 tint; };
struct V { float4 at : SV_Position; float4 color : COLOR; };
V vs(float2 at : POSITION, float4 color : COLOR) { V v; v.at = float4(at, 0, 1); v.color = color; return v; }
float4 ps(V v) : SV_Target { return v.color * tint; }
