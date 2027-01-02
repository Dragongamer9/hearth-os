// Vulkan as a Windows program uses it, and the same file as a program of Linux' own to compare with: counting, a triangle, being called back, a window's
// pictures, and how long calls take.
#ifdef _WIN32
#include <windows.h>
#define VK_USE_PLATFORM_WIN32_KHR
#else
#include <time.h>
#endif
#include <vulkan/vulkan.h>
#include "picture.h"
#include "squares.h"
#include "vert.h"
#include "frag.h"
#define OK(x) do { VkResult r_ = (x); MUST(r_ == VK_SUCCESS, "gave %d", r_); } while (0)
#define ASKED(n) PFN_##n n##_ = (PFN_##n)vkGetInstanceProcAddr(instance, #n)

static double now(void) {
#ifdef _WIN32
    LARGE_INTEGER a, f; QueryPerformanceCounter(&a); QueryPerformanceFrequency(&f); return (double)a.QuadPart / f.QuadPart * 1e9;
#else
    struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1e9 + t.tv_nsec;
#endif
}

// The program's own memory: each piece knows how big it is, and how many there are is counted.
static volatile long pieces, given; static int mine = 42;
static void *VKAPI_PTR take(void *u, size_t n, size_t align, VkSystemAllocationScope s) {
    IS(u == &mine); IS(s <= VK_SYSTEM_ALLOCATION_SCOPE_INSTANCE);
    if (align < 32) align = 32;
    char *p = malloc(n + align * 2), *q = (char *)(((size_t)p + align * 2 - 1) & ~(align - 1));
    ((void **)q)[-1] = p; ((size_t *)q)[-2] = n;
    __sync_fetch_and_add(&pieces, 1); __sync_fetch_and_add(&given, 1);
    return q;
}
static void VKAPI_PTR give(void *u, void *q) { IS(u == &mine); if (q) { free(((void **)q)[-1]); __sync_fetch_and_sub(&pieces, 1); } }
static void *VKAPI_PTR more(void *u, void *q, size_t n, size_t align, VkSystemAllocationScope s) {
    if (!q) return take(u, n, align, s);
    if (!n) { give(u, q); return 0; }
    size_t was = ((size_t *)q)[-2]; void *r = take(u, n, align, s); memcpy(r, q, was < n ? was : n); give(u, q); return r;
}
static int heard; static char last[64];
static VkBool32 VKAPI_PTR said(VkDebugUtilsMessageSeverityFlagBitsEXT how, VkDebugUtilsMessageTypeFlagsEXT kind, const VkDebugUtilsMessengerCallbackDataEXT *d, void *u) {
    IS(u == &heard);
    if (d->pMessageIdName && !strcmp(d->pMessageIdName, "mine")) { heard++; IS(how == VK_DEBUG_UTILS_MESSAGE_SEVERITY_WARNING_BIT_EXT); IS(kind == VK_DEBUG_UTILS_MESSAGE_TYPE_GENERAL_BIT_EXT); snprintf(last, sizeof last, "%s", d->pMessage); }
    return VK_FALSE;
}

static VkPhysicalDevice card; static VkDevice dev; static VkQueue queue; static VkCommandPool pool; static VkAllocationCallbacks keep = {&mine, take, more, give, 0, 0};
static VkDeviceMemory memory(VkMemoryRequirements r, VkMemoryPropertyFlags want) {
    VkPhysicalDeviceMemoryProperties m; vkGetPhysicalDeviceMemoryProperties(card, &m);
    for (unsigned i = 0; i < m.memoryTypeCount; i++) if (r.memoryTypeBits >> i & 1 && (m.memoryTypes[i].propertyFlags & want) == want) {
        VkMemoryAllocateInfo a = {VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO, 0, r.size, i}; VkDeviceMemory d; OK(vkAllocateMemory(dev, &a, &keep, &d)); return d; }
    MUST(0, "no such memory"); return 0;
}
static VkBuffer buffer(size_t n, VkBufferUsageFlags how, VkDeviceMemory *mem, void **p) {
    VkBufferCreateInfo c = {VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO, 0, 0, n, how}; VkBuffer b; OK(vkCreateBuffer(dev, &c, &keep, &b));
    VkMemoryRequirements r; vkGetBufferMemoryRequirements(dev, b, &r); IS(r.size >= n);
    *mem = memory(r, VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT); OK(vkBindBufferMemory(dev, b, *mem, 0)); OK(vkMapMemory(dev, *mem, 0, VK_WHOLE_SIZE, 0, p)); return b;
}
static VkShaderModule shader(const unsigned *c, size_t n) { VkShaderModuleCreateInfo i = {VK_STRUCTURE_TYPE_SHADER_MODULE_CREATE_INFO, 0, 0, n, c}; VkShaderModule m; OK(vkCreateShaderModule(dev, &i, &keep, &m)); return m; }
static VkCommandBuffer begin(void) {
    VkCommandBufferAllocateInfo a = {VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO, 0, pool, VK_COMMAND_BUFFER_LEVEL_PRIMARY, 1}; VkCommandBuffer c; OK(vkAllocateCommandBuffers(dev, &a, &c));
    VkCommandBufferBeginInfo b = {VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO}; OK(vkBeginCommandBuffer(c, &b)); return c;
}
static void run(VkCommandBuffer c) { OK(vkEndCommandBuffer(c)); VkSubmitInfo s = {VK_STRUCTURE_TYPE_SUBMIT_INFO, 0, 0, 0, 0, 1, &c}; OK(vkQueueSubmit(queue, 1, &s, 0)); OK(vkQueueWaitIdle(queue)); vkFreeCommandBuffers(dev, pool, 1, &c); }
static void turn(VkCommandBuffer c, VkImage i, VkImageLayout from, VkImageLayout to) {
    VkImageMemoryBarrier b = {VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER, 0, VK_ACCESS_MEMORY_WRITE_BIT, VK_ACCESS_MEMORY_READ_BIT | VK_ACCESS_MEMORY_WRITE_BIT, from, to, VK_QUEUE_FAMILY_IGNORED, VK_QUEUE_FAMILY_IGNORED, i, {VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1}};
    vkCmdPipelineBarrier(c, VK_PIPELINE_STAGE_ALL_COMMANDS_BIT, VK_PIPELINE_STAGE_ALL_COMMANDS_BIT, 0, 0, 0, 0, 0, 1, &b);
}

static void counting(void) {
    enum { N = 1024 };
    VkDeviceMemory mem; unsigned *n; VkBuffer b = buffer(N * 4, VK_BUFFER_USAGE_STORAGE_BUFFER_BIT, &mem, (void **)&n); memset(n, 0xee, N * 4);
    VkDescriptorSetLayoutBinding one = {0, VK_DESCRIPTOR_TYPE_STORAGE_BUFFER, 1, VK_SHADER_STAGE_COMPUTE_BIT}; VkDescriptorSetLayoutCreateInfo lc = {VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_CREATE_INFO, 0, 0, 1, &one}; VkDescriptorSetLayout l; OK(vkCreateDescriptorSetLayout(dev, &lc, &keep, &l));
    VkPushConstantRange push = {VK_SHADER_STAGE_COMPUTE_BIT, 0, 4}; VkPipelineLayoutCreateInfo pc = {VK_STRUCTURE_TYPE_PIPELINE_LAYOUT_CREATE_INFO, 0, 0, 1, &l, 1, &push}; VkPipelineLayout pl; OK(vkCreatePipelineLayout(dev, &pc, &keep, &pl));
    VkShaderModule m = shader(squares, sizeof squares);
    VkComputePipelineCreateInfo cc = {VK_STRUCTURE_TYPE_COMPUTE_PIPELINE_CREATE_INFO, 0, 0, {VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO, 0, 0, VK_SHADER_STAGE_COMPUTE_BIT, m, "main"}, pl}; VkPipeline p; OK(vkCreateComputePipelines(dev, 0, 1, &cc, &keep, &p));
    VkDescriptorPoolSize size = {VK_DESCRIPTOR_TYPE_STORAGE_BUFFER, 1}; VkDescriptorPoolCreateInfo dc = {VK_STRUCTURE_TYPE_DESCRIPTOR_POOL_CREATE_INFO, 0, 0, 1, 1, &size}; VkDescriptorPool dp; OK(vkCreateDescriptorPool(dev, &dc, &keep, &dp));
    VkDescriptorSetAllocateInfo da = {VK_STRUCTURE_TYPE_DESCRIPTOR_SET_ALLOCATE_INFO, 0, dp, 1, &l}; VkDescriptorSet s; OK(vkAllocateDescriptorSets(dev, &da, &s));
    VkDescriptorBufferInfo bi = {b, 0, VK_WHOLE_SIZE}; VkWriteDescriptorSet w = {VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET, 0, s, 0, 0, 1, VK_DESCRIPTOR_TYPE_STORAGE_BUFFER, 0, &bi}; vkUpdateDescriptorSets(dev, 1, &w, 0, 0);
    VkCommandBuffer c = begin(); unsigned add = 7;
    vkCmdBindPipeline(c, VK_PIPELINE_BIND_POINT_COMPUTE, p); vkCmdBindDescriptorSets(c, VK_PIPELINE_BIND_POINT_COMPUTE, pl, 0, 1, &s, 0, 0); vkCmdPushConstants(c, pl, VK_SHADER_STAGE_COMPUTE_BIT, 0, 4, &add); vkCmdDispatch(c, N / 64, 1, 1); run(c);
    int bad = 0; for (unsigned i = 0; i < N; i++) bad += n[i] != i * i + 7; IS(!bad, "%d of %d", bad, N);
    vkDestroyDescriptorPool(dev, dp, &keep); vkDestroyPipeline(dev, p, &keep); vkDestroyShaderModule(dev, m, &keep); vkDestroyPipelineLayout(dev, pl, &keep); vkDestroyDescriptorSetLayout(dev, l, &keep); vkDestroyBuffer(dev, b, &keep); vkFreeMemory(dev, mem, &keep);
    printf("counted\n");
}

static void triangle(const char *name) {
    enum { W = 320, H = 240 };
    VkImageCreateInfo ic = {VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO, 0, 0, VK_IMAGE_TYPE_2D, VK_FORMAT_R8G8B8A8_UNORM, {W, H, 1}, 1, 1, VK_SAMPLE_COUNT_1_BIT, VK_IMAGE_TILING_OPTIMAL, VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT | VK_IMAGE_USAGE_TRANSFER_SRC_BIT}; VkImage i; OK(vkCreateImage(dev, &ic, &keep, &i));
    VkMemoryRequirements r; vkGetImageMemoryRequirements(dev, i, &r); VkDeviceMemory im = memory(r, 0), bm; OK(vkBindImageMemory(dev, i, im, 0));
    VkImageViewCreateInfo vc = {VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO, 0, 0, i, VK_IMAGE_VIEW_TYPE_2D, VK_FORMAT_R8G8B8A8_UNORM, {0}, {VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1}}; VkImageView v; OK(vkCreateImageView(dev, &vc, &keep, &v));
    unsigned char *p; VkBuffer b = buffer(W * H * 4, VK_BUFFER_USAGE_TRANSFER_DST_BIT, &bm, (void **)&p);
    VkShaderModule vs = shader(vert, sizeof vert), fs = shader(frag, sizeof frag);
    VkPipelineLayoutCreateInfo pc = {VK_STRUCTURE_TYPE_PIPELINE_LAYOUT_CREATE_INFO}; VkPipelineLayout pl; OK(vkCreatePipelineLayout(dev, &pc, &keep, &pl));
    VkPipelineShaderStageCreateInfo st[2] = {{VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO, 0, 0, VK_SHADER_STAGE_VERTEX_BIT, vs, "main"}, {VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO, 0, 0, VK_SHADER_STAGE_FRAGMENT_BIT, fs, "main"}};
    VkPipelineVertexInputStateCreateInfo vi = {VK_STRUCTURE_TYPE_PIPELINE_VERTEX_INPUT_STATE_CREATE_INFO}; VkPipelineInputAssemblyStateCreateInfo ia = {VK_STRUCTURE_TYPE_PIPELINE_INPUT_ASSEMBLY_STATE_CREATE_INFO, 0, 0, VK_PRIMITIVE_TOPOLOGY_TRIANGLE_LIST};
    VkPipelineViewportStateCreateInfo vp = {VK_STRUCTURE_TYPE_PIPELINE_VIEWPORT_STATE_CREATE_INFO, 0, 0, 1, 0, 1, 0}; VkPipelineRasterizationStateCreateInfo rs = {VK_STRUCTURE_TYPE_PIPELINE_RASTERIZATION_STATE_CREATE_INFO}; rs.lineWidth = 1;
    VkPipelineMultisampleStateCreateInfo ms = {VK_STRUCTURE_TYPE_PIPELINE_MULTISAMPLE_STATE_CREATE_INFO, 0, 0, VK_SAMPLE_COUNT_1_BIT}; VkPipelineColorBlendAttachmentState ca = {0}; ca.colorWriteMask = 15; VkPipelineColorBlendStateCreateInfo cb = {VK_STRUCTURE_TYPE_PIPELINE_COLOR_BLEND_STATE_CREATE_INFO, 0, 0, 0, 0, 1, &ca};
    VkDynamicState dy[2] = {VK_DYNAMIC_STATE_VIEWPORT, VK_DYNAMIC_STATE_SCISSOR}; VkPipelineDynamicStateCreateInfo ds = {VK_STRUCTURE_TYPE_PIPELINE_DYNAMIC_STATE_CREATE_INFO, 0, 0, 2, dy};
    VkFormat f = VK_FORMAT_R8G8B8A8_UNORM; VkPipelineRenderingCreateInfo rc = {VK_STRUCTURE_TYPE_PIPELINE_RENDERING_CREATE_INFO, 0, 0, 1, &f};
    VkGraphicsPipelineCreateInfo gc = {VK_STRUCTURE_TYPE_GRAPHICS_PIPELINE_CREATE_INFO, &rc, 0, 2, st, &vi, &ia, 0, &vp, &rs, &ms, 0, &cb, &ds, pl}; VkPipeline g; OK(vkCreateGraphicsPipelines(dev, 0, 1, &gc, &keep, &g));
    VkCommandBuffer c = begin(); turn(c, i, VK_IMAGE_LAYOUT_UNDEFINED, VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL);
    VkRenderingAttachmentInfo at = {VK_STRUCTURE_TYPE_RENDERING_ATTACHMENT_INFO}; at.imageView = v; at.imageLayout = VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL; at.loadOp = VK_ATTACHMENT_LOAD_OP_CLEAR; at.storeOp = VK_ATTACHMENT_STORE_OP_STORE; for (int k = 0; k < 3; k++) at.clearValue.color.float32[k] = 0.2f;
    VkRenderingInfo ri = {VK_STRUCTURE_TYPE_RENDERING_INFO, 0, 0, {{0, 0}, {W, H}}, 1, 0, 1, &at}; vkCmdBeginRendering(c, &ri);
    VkViewport view = {0, 0, W, H, 0, 1}; VkRect2D all = {{0, 0}, {W, H}}; vkCmdSetViewport(c, 0, 1, &view); vkCmdSetScissor(c, 0, 1, &all); vkCmdBindPipeline(c, VK_PIPELINE_BIND_POINT_GRAPHICS, g); vkCmdDraw(c, 3, 1, 0, 0); vkCmdEndRendering(c);
    turn(c, i, VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL, VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL);
    VkBufferImageCopy copy = {0, 0, 0, {VK_IMAGE_ASPECT_COLOR_BIT, 0, 0, 1}, {0, 0, 0}, {W, H, 1}}; vkCmdCopyImageToBuffer(c, i, VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL, b, 1, &copy); run(c);
    picture(name, p, W, H, W * 4, 0); triangle_is_right(p, W, H, W * 4, 0);
    vkDestroyPipeline(dev, g, &keep); vkDestroyPipelineLayout(dev, pl, &keep); vkDestroyShaderModule(dev, vs, &keep); vkDestroyShaderModule(dev, fs, &keep); vkDestroyBuffer(dev, b, &keep); vkDestroyImageView(dev, v, &keep); vkDestroyImage(dev, i, &keep); vkFreeMemory(dev, im, &keep); vkFreeMemory(dev, bm, &keep);
    printf("drawn\n");
}

static void times(VkInstance instance) {
    enum { N = 2000000 };
    VkFenceCreateInfo fc = {VK_STRUCTURE_TYPE_FENCE_CREATE_INFO}; VkFence f; OK(vkCreateFence(dev, &fc, 0, &f));
    PFN_vkGetFenceStatus direct = (PFN_vkGetFenceStatus)vkGetDeviceProcAddr(dev, "vkGetFenceStatus"), by_instance = (PFN_vkGetFenceStatus)vkGetInstanceProcAddr(instance, "vkGetFenceStatus");
    PFN_vkCmdSetStencilReference set = (PFN_vkCmdSetStencilReference)vkGetDeviceProcAddr(dev, "vkCmdSetStencilReference"); MUST(direct && by_instance && set);
    double best[4] = {1e9, 1e9, 1e9, 1e9};
    for (int k = 0; k < 7; k++) {
        double t[5]; t[0] = now();
        for (int i = 0; i < N; i++) vkGetFenceStatus(dev, f);
        t[1] = now(); for (int i = 0; i < N; i++) direct(dev, f);
        t[2] = now(); for (int i = 0; i < N; i++) by_instance(dev, f);
        t[3] = now();
        for (int j = 0; j < 4; j++) { VkCommandBuffer c = begin(); double a = now(); for (int i = 0; i < 100000; i++) set(c, VK_STENCIL_FACE_FRONT_BIT, i); a = (now() - a) / 100000; if (a < best[3]) best[3] = a; OK(vkEndCommandBuffer(c)); vkFreeCommandBuffers(dev, pool, 1, &c); }
        for (int i = 0; i < 3; i++) if ((t[i + 1] - t[i]) / N < best[i]) best[i] = (t[i + 1] - t[i]) / N;
    }
    vkDestroyFence(dev, f, 0);
    printf("TIMES ns each: vkGetFenceStatus by name %.1f, by vkGetDeviceProcAddr %.1f, by vkGetInstanceProcAddr %.1f; vkCmdSetStencilReference %.1f\n", best[0], best[1], best[2], best[3]);
}

#ifdef _WIN32
// A window's pictures, one after the other (nobody sees them as long as windows aren't there).
static void shown(VkInstance instance, unsigned family) {
    VkWin32SurfaceCreateInfoKHR wc = {VK_STRUCTURE_TYPE_WIN32_SURFACE_CREATE_INFO_KHR, 0, 0, GetModuleHandleA(0), (HWND)0x1234}; VkSurfaceKHR s; OK(vkCreateWin32SurfaceKHR(instance, &wc, &keep, &s));
    IS(vkGetPhysicalDeviceWin32PresentationSupportKHR(card, family)); VkBool32 can = 0; OK(vkGetPhysicalDeviceSurfaceSupportKHR(card, family, s, &can)); IS(can);
    VkSurfaceCapabilitiesKHR cap; OK(vkGetPhysicalDeviceSurfaceCapabilitiesKHR(card, s, &cap)); unsigned n = 0; OK(vkGetPhysicalDeviceSurfaceFormatsKHR(card, s, &n, 0)); MUST(n); VkSurfaceFormatKHR *f = calloc(n, sizeof *f); OK(vkGetPhysicalDeviceSurfaceFormatsKHR(card, s, &n, f));
    VkSwapchainCreateInfoKHR sc = {VK_STRUCTURE_TYPE_SWAPCHAIN_CREATE_INFO_KHR, 0, 0, s, cap.minImageCount > 2 ? cap.minImageCount : 2, f[0].format, f[0].colorSpace, {640, 360}, 1, VK_IMAGE_USAGE_TRANSFER_DST_BIT, VK_SHARING_MODE_EXCLUSIVE, 0, 0, cap.currentTransform, VK_COMPOSITE_ALPHA_OPAQUE_BIT_KHR, VK_PRESENT_MODE_FIFO_KHR, VK_TRUE}; VkSwapchainKHR w; OK(vkCreateSwapchainKHR(dev, &sc, &keep, &w));
    VkImage im[16]; n = 16; OK(vkGetSwapchainImagesKHR(dev, w, &n, im)); IS(n >= 2);
    VkFenceCreateInfo fc = {VK_STRUCTURE_TYPE_FENCE_CREATE_INFO}; VkFence fence; OK(vkCreateFence(dev, &fc, &keep, &fence));
    for (int k = 0; k < 10; k++) {
        unsigned i; OK(vkAcquireNextImageKHR(dev, w, ~0ull, 0, fence, &i)); OK(vkWaitForFences(dev, 1, &fence, 1, ~0ull)); OK(vkResetFences(dev, 1, &fence)); MUST(i < n);
        VkCommandBuffer c = begin(); turn(c, im[i], VK_IMAGE_LAYOUT_UNDEFINED, VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL); VkClearColorValue color = {{k / 10.f, 0, 0, 1}}; VkImageSubresourceRange all = {VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1}; vkCmdClearColorImage(c, im[i], VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, &color, 1, &all); turn(c, im[i], VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, VK_IMAGE_LAYOUT_PRESENT_SRC_KHR); run(c);
        VkPresentInfoKHR pi = {VK_STRUCTURE_TYPE_PRESENT_INFO_KHR, 0, 0, 0, 1, &w, &i}; OK(vkQueuePresentKHR(queue, &pi));
    }
    vkDestroyFence(dev, fence, &keep); vkDestroySwapchainKHR(dev, w, &keep); vkDestroySurfaceKHR(instance, s, &keep); free(f);
    printf("shown\n");
}
#endif

int main(int argc, char **argv) {
    unsigned n = 0; OK(vkEnumerateInstanceExtensionProperties(0, &n, 0)); VkExtensionProperties *e = calloc(n, sizeof *e); OK(vkEnumerateInstanceExtensionProperties(0, &n, e));
    int win = 0, way = 0; for (unsigned i = 0; i < n; i++) { win += !strcmp(e[i].extensionName, "VK_KHR_win32_surface"); way += !strcmp(e[i].extensionName, "VK_KHR_wayland_surface"); }
    const char *names[] = {"VK_EXT_debug_utils", "VK_KHR_surface", "VK_KHR_win32_surface"}; unsigned want = 1;
#ifdef _WIN32
    IS(win == 1); IS(!way); want = 3; n = 1; IS(vkEnumerateInstanceExtensionProperties(0, &n, e) == VK_INCOMPLETE); IS(n == 1);
    IS(!vkGetInstanceProcAddr(0, "vkNothingAtAll"));
#endif
    VkDebugUtilsMessengerCreateInfoEXT mc = {VK_STRUCTURE_TYPE_DEBUG_UTILS_MESSENGER_CREATE_INFO_EXT, 0, 0, 0x1111, 7, said, &heard};
    VkApplicationInfo app = {VK_STRUCTURE_TYPE_APPLICATION_INFO, 0, "test", 1, "test", 1, VK_API_VERSION_1_3}; VkInstanceCreateInfo ic = {VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO, &mc, 0, &app, 0, 0, want, names}; VkInstance instance; OK(vkCreateInstance(&ic, &keep, &instance));
    ASKED(vkCreateDebugUtilsMessengerEXT); ASKED(vkDestroyDebugUtilsMessengerEXT); ASKED(vkSubmitDebugUtilsMessageEXT); MUST(vkCreateDebugUtilsMessengerEXT_ && vkDestroyDebugUtilsMessengerEXT_ && vkSubmitDebugUtilsMessageEXT_); IS(!vkGetInstanceProcAddr(instance, "vkNothingAtAll"));
    VkDebugUtilsMessengerEXT m; OK(vkCreateDebugUtilsMessengerEXT_(instance, &mc, &keep, &m));
    VkDebugUtilsMessengerCallbackDataEXT d = {VK_STRUCTURE_TYPE_DEBUG_UTILS_MESSENGER_CALLBACK_DATA_EXT}; d.pMessageIdName = "mine"; d.pMessage = "hello back"; vkSubmitDebugUtilsMessageEXT_(instance, VK_DEBUG_UTILS_MESSAGE_SEVERITY_WARNING_BIT_EXT, VK_DEBUG_UTILS_MESSAGE_TYPE_GENERAL_BIT_EXT, &d);
    IS(heard == 1, "%d", heard); IS(!strcmp(last, "hello back"), "%s", last);
    n = 1; VkResult r = vkEnumeratePhysicalDevices(instance, &n, &card); MUST(r >= 0 && n == 1, "%d, %u", r, n);
    VkPhysicalDeviceProperties pr; vkGetPhysicalDeviceProperties(card, &pr); printf("on %s, Vulkan %u.%u.%u\n", pr.deviceName, VK_API_VERSION_MAJOR(pr.apiVersion), VK_API_VERSION_MINOR(pr.apiVersion), VK_API_VERSION_PATCH(pr.apiVersion));
    VkQueueFamilyProperties q[16]; n = 16; vkGetPhysicalDeviceQueueFamilyProperties(card, &n, q); unsigned family = 0; while (family < n && (q[family].queueFlags & 3) != 3) family++; MUST(family < n);
    float one = 1; VkDeviceQueueCreateInfo qc = {VK_STRUCTURE_TYPE_DEVICE_QUEUE_CREATE_INFO, 0, 0, family, 1, &one}; VkPhysicalDeviceVulkan13Features f13 = {VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_3_FEATURES}; f13.dynamicRendering = 1; const char *swap = "VK_KHR_swapchain";
    VkDeviceCreateInfo dc = {VK_STRUCTURE_TYPE_DEVICE_CREATE_INFO, &f13, 0, 1, &qc, 0, 0, want == 3, &swap}; OK(vkCreateDevice(card, &dc, &keep, &dev));
    vkGetDeviceQueue(dev, family, 0, &queue); VkCommandPoolCreateInfo cp = {VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO, 0, VK_COMMAND_POOL_CREATE_RESET_COMMAND_BUFFER_BIT, family}; OK(vkCreateCommandPool(dev, &cp, &keep, &pool));
    IS(!vkGetDeviceProcAddr(dev, "vkNothingAtAll"));
    counting(); triangle(argc > 1 ? argv[1] : "vulkan.png");
#ifdef _WIN32
    shown(instance, family);
#endif
    times(instance);
    // A second one at the same time: what was asked for the first has to be right for both.
    VkDevice first = dev; VkQueue q1 = queue; VkCommandPool p1 = pool; OK(vkCreateDevice(card, &dc, &keep, &dev)); vkGetDeviceQueue(dev, family, 0, &queue); OK(vkCreateCommandPool(dev, &cp, &keep, &pool)); counting();
    vkDestroyCommandPool(dev, pool, &keep); vkDestroyDevice(dev, &keep); dev = first; queue = q1; pool = p1; counting();
    vkDestroyCommandPool(dev, pool, &keep); vkDestroyDevice(dev, &keep); vkDestroyDebugUtilsMessengerEXT_(instance, m, &keep); vkDestroyInstance(instance, &keep);
    IS(given > 0); IS(pieces == 0, "%ld pieces of memory left", pieces);
    printf("memory given %ld times\n%s\n", given, wrong ? "NOT RIGHT" : "ALL RIGHT");
    return wrong ? 1 : 77;
}
