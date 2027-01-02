// Direct3D 12 without a window: the same triangle with everything done by hand, as the newest games do.
#define WIDL_EXPLICIT_AGGREGATE_RETURNS
#define INITGUID
#include <windows.h>
#include <d3d12.h>
#include <dxgi1_4.h>
#include "picture.h"
#include "shaders.h"
#define OK(x) do { HRESULT r_ = (x); MUST(SUCCEEDED(r_), "gave %#lx", (unsigned long)r_); } while (0)
#define NEW(T, p) T *p = 0
#define GET(p) __uuidof(*p), (void **)&p

int main() {
    enum { W = 320, H = 240 };
    NEW(ID3D12Device, d); OK(D3D12CreateDevice(0, D3D_FEATURE_LEVEL_11_0, IID_ID3D12Device, (void **)&d)); printf("made\n"); fflush(stdout);
    D3D12_COMMAND_QUEUE_DESC qd = {}; NEW(ID3D12CommandQueue, q); OK(d->CreateCommandQueue(&qd, IID_ID3D12CommandQueue, (void **)&q));
    NEW(ID3D12CommandAllocator, a); OK(d->CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT, IID_ID3D12CommandAllocator, (void **)&a)); NEW(ID3D12GraphicsCommandList, c); OK(d->CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, a, 0, IID_ID3D12GraphicsCommandList, (void **)&c));
    D3D12_RESOURCE_DESC td = {}; td.Dimension = D3D12_RESOURCE_DIMENSION_TEXTURE2D; td.Width = W; td.Height = H; td.DepthOrArraySize = td.MipLevels = 1; td.Format = DXGI_FORMAT_R8G8B8A8_UNORM; td.SampleDesc.Count = 1; td.Flags = D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET;
    D3D12_HEAP_PROPERTIES own = {D3D12_HEAP_TYPE_DEFAULT}, up = {D3D12_HEAP_TYPE_UPLOAD}, back = {D3D12_HEAP_TYPE_READBACK}; D3D12_CLEAR_VALUE cv = {}; cv.Format = td.Format; for (int i = 0; i < 3; i++) cv.Color[i] = .2f; cv.Color[3] = 1;
    NEW(ID3D12Resource, t); OK(d->CreateCommittedResource(&own, D3D12_HEAP_FLAG_NONE, &td, D3D12_RESOURCE_STATE_RENDER_TARGET, &cv, IID_ID3D12Resource, (void **)&t));
    D3D12_DESCRIPTOR_HEAP_DESC hd = {D3D12_DESCRIPTOR_HEAP_TYPE_RTV, 1}; NEW(ID3D12DescriptorHeap, h); OK(d->CreateDescriptorHeap(&hd, IID_ID3D12DescriptorHeap, (void **)&h)); D3D12_CPU_DESCRIPTOR_HANDLE rt; h->GetCPUDescriptorHandleForHeapStart(&rt); d->CreateRenderTargetView(t, 0, rt);
    D3D12_PLACED_SUBRESOURCE_FOOTPRINT f; UINT64 size; d->GetCopyableFootprints(&td, 0, 1, 0, &f, 0, 0, &size); IS(f.Footprint.RowPitch == 1280, "%u", f.Footprint.RowPitch);
    D3D12_RESOURCE_DESC bd = {}; bd.Dimension = D3D12_RESOURCE_DIMENSION_BUFFER; bd.Width = size; bd.Height = bd.DepthOrArraySize = bd.MipLevels = 1; bd.SampleDesc.Count = 1; bd.Layout = D3D12_TEXTURE_LAYOUT_ROW_MAJOR;
    NEW(ID3D12Resource, b); OK(d->CreateCommittedResource(&back, D3D12_HEAP_FLAG_NONE, &bd, D3D12_RESOURCE_STATE_COPY_DEST, 0, IID_ID3D12Resource, (void **)&b));
    bd.Width = 65536; NEW(ID3D12Resource, v); OK(d->CreateCommittedResource(&up, D3D12_HEAP_FLAG_NONE, &bd, D3D12_RESOURCE_STATE_GENERIC_READ, 0, IID_ID3D12Resource, (void **)&v));
    float data[3][8] = {{0, .8f, 0, 1, 1, 0, 0, 1}, {.8f, -.8f, 0, 1, 0, 1, 0, 1}, {-.8f, -.8f, 0, 1, 0, 0, 1, 1}}, white[4] = {1, 1, 1, 1}; char *p; OK(v->Map(0, 0, (void **)&p)); memcpy(p, data, sizeof data); memcpy(p + 256, white, 16); v->Unmap(0, 0);
    D3D12_ROOT_PARAMETER rp = {}; rp.ParameterType = D3D12_ROOT_PARAMETER_TYPE_CBV; D3D12_ROOT_SIGNATURE_DESC rd = {1, &rp, 0, 0, D3D12_ROOT_SIGNATURE_FLAG_ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT}; ID3DBlob *rb = 0; OK(D3D12SerializeRootSignature(&rd, D3D_ROOT_SIGNATURE_VERSION_1, &rb, 0));
    NEW(ID3D12RootSignature, rs); OK(d->CreateRootSignature(0, rb->GetBufferPointer(), rb->GetBufferSize(), IID_ID3D12RootSignature, (void **)&rs));
    D3D12_INPUT_ELEMENT_DESC il[] = {{"POSITION", 0, DXGI_FORMAT_R32G32B32A32_FLOAT, 0, 0, D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA, 0}, {"COLOR", 0, DXGI_FORMAT_R32G32B32A32_FLOAT, 0, 16, D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA, 0}};
    D3D12_GRAPHICS_PIPELINE_STATE_DESC pd = {}; pd.pRootSignature = rs; pd.VS = {vs11, sizeof vs11}; pd.PS = {ps11, sizeof ps11}; pd.BlendState.RenderTarget[0].RenderTargetWriteMask = 15; pd.SampleMask = ~0u; pd.RasterizerState.FillMode = D3D12_FILL_MODE_SOLID; pd.RasterizerState.CullMode = D3D12_CULL_MODE_NONE; pd.InputLayout = {il, 2}; pd.PrimitiveTopologyType = D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE; pd.NumRenderTargets = 1; pd.RTVFormats[0] = td.Format; pd.SampleDesc.Count = 1;
    NEW(ID3D12PipelineState, ps); OK(d->CreateGraphicsPipelineState(&pd, IID_ID3D12PipelineState, (void **)&ps));
    c->ClearRenderTargetView(rt, cv.Color, 0, 0); c->OMSetRenderTargets(1, &rt, 0, 0); D3D12_VIEWPORT vp = {0, 0, W, H, 0, 1}; D3D12_RECT all = {0, 0, W, H}; c->RSSetViewports(1, &vp); c->RSSetScissorRects(1, &all);
    c->SetGraphicsRootSignature(rs); c->SetPipelineState(ps); c->SetGraphicsRootConstantBufferView(0, v->GetGPUVirtualAddress() + 256); D3D12_VERTEX_BUFFER_VIEW vb = {v->GetGPUVirtualAddress(), sizeof data, 32}; c->IASetVertexBuffers(0, 1, &vb); c->IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST); c->DrawInstanced(3, 1, 0, 0);
    D3D12_RESOURCE_BARRIER rb2 = {}; rb2.Transition = {t, 0, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_COPY_SOURCE}; c->ResourceBarrier(1, &rb2);
    D3D12_TEXTURE_COPY_LOCATION to = {}, from = {}; to.pResource = b; to.Type = D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT; to.PlacedFootprint = f; from.pResource = t; from.Type = D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX; c->CopyTextureRegion(&to, 0, 0, 0, &from, 0); OK(c->Close());
    ID3D12CommandList *lists[] = {c}; q->ExecuteCommandLists(1, lists); NEW(ID3D12Fence, fe); OK(d->CreateFence(0, D3D12_FENCE_FLAG_NONE, IID_ID3D12Fence, (void **)&fe)); HANDLE e = CreateEventA(0, 0, 0, 0); OK(q->Signal(fe, 1)); OK(fe->SetEventOnCompletion(1, e)); MUST(WaitForSingleObject(e, 60000) == 0);
    unsigned char *m; OK(b->Map(0, 0, (void **)&m)); picture("d3d12.png", m, W, H, f.Footprint.RowPitch, 0); triangle_is_right(m, W, H, f.Footprint.RowPitch, 0); b->Unmap(0, 0);
    fe->Release(); ps->Release(); rs->Release(); rb->Release(); v->Release(); b->Release(); h->Release(); t->Release(); c->Release(); a->Release(); q->Release(); IS(d->Release() == 0);
    printf("%s\n", wrong ? "NOT RIGHT" : "ALL RIGHT"); fflush(stdout);
    return wrong ? 1 : 77;
}
