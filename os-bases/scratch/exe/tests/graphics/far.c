// A layer for Vulkan that's only for tests: it makes the driver one whose memory shows up far above 4 GB, as some real ones' does, and that can be told where
// to put it (VK_EXT_map_memory_placed), or can't (FAR_DEAF=1). Each piece of memory is a file in memory that the driver is given.
// Written from Khronos' pages on layers (LoaderLayerInterface.md) and on the extension.
#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>
#include <pthread.h>
#include <vulkan/vulkan.h>
#include <vulkan/vk_layer.h>
#define PLACE "VK_EXT_map_memory_placed"
typedef struct { VkStructureType kind; void *next; VkBool32 placed, range, keep; } Can;
typedef struct { VkStructureType kind; const void *next; void *at; } Where;
typedef struct { VkStructureType kind; const void *next; VkFlags how; VkDeviceMemory memory; VkDeviceSize offset, size; } How;
enum { CAN = 1000272000, WHERE = 1000272002, N = 4096 };

static PFN_vkGetInstanceProcAddr gi; static PFN_vkGetDeviceProcAddr gd; static VkInstance instance; static VkDevice dev;
static pthread_mutex_t one = PTHREAD_MUTEX_INITIALIZER;
static struct { VkDeviceMemory m; int fd; size_t n; void *own, *at; } all[N];
static int deaf(void) { const char *e = getenv("FAR_DEAF"); return e && *e == '1'; }
#define NEXT_I(f) ((PFN_##f)gi(instance, #f))
#define NEXT_D(f) ((PFN_##f)gd(dev, #f))

static VkResult VKAPI_CALL create_instance(const VkInstanceCreateInfo *c, const VkAllocationCallbacks *k, VkInstance *out) {
    VkLayerInstanceCreateInfo *l = (void *)c->pNext;
    while (l && !(l->sType == VK_STRUCTURE_TYPE_LOADER_INSTANCE_CREATE_INFO && l->function == VK_LAYER_LINK_INFO)) l = (void *)l->pNext;
    gi = l->u.pLayerInfo->pfnNextGetInstanceProcAddr; l->u.pLayerInfo = l->u.pLayerInfo->pNext;
    VkResult r = ((PFN_vkCreateInstance)gi(0, "vkCreateInstance"))(c, k, out); if (!r) instance = *out; return r;
}
static VkResult VKAPI_CALL extensions(VkPhysicalDevice p, const char *layer, uint32_t *n, VkExtensionProperties *e) {
    if (layer && !strcmp(layer, "VK_LAYER_TEST_far")) { *n = 0; return VK_SUCCESS; }
    uint32_t m = 0; NEXT_I(vkEnumerateDeviceExtensionProperties)(p, layer, &m, 0); VkExtensionProperties *a = calloc(m + 1, sizeof *a); NEXT_I(vkEnumerateDeviceExtensionProperties)(p, layer, &m, a);
    if (!deaf()) strcpy(a[m++].extensionName, PLACE);
    VkResult r = VK_SUCCESS; if (e) { if (*n < m) { m = *n; r = VK_INCOMPLETE; } memcpy(e, a, m * sizeof *a); } *n = m; free(a); return r;
}
static void VKAPI_CALL features(VkPhysicalDevice p, VkPhysicalDeviceFeatures2 *f) { NEXT_I(vkGetPhysicalDeviceFeatures2)(p, f); for (Can *c = f->pNext; c; c = c->next) if (c->kind == CAN && !deaf()) c->placed = 1; }
static VkResult VKAPI_CALL create_device(VkPhysicalDevice p, const VkDeviceCreateInfo *c, const VkAllocationCallbacks *k, VkDevice *out) {
    VkLayerDeviceCreateInfo *l = (void *)c->pNext; int asked = 0, on = 0;
    while (l && !(l->sType == VK_STRUCTURE_TYPE_LOADER_DEVICE_CREATE_INFO && l->function == VK_LAYER_LINK_INFO)) l = (void *)l->pNext;
    gd = l->u.pLayerInfo->pfnNextGetDeviceProcAddr; PFN_vkGetInstanceProcAddr g = l->u.pLayerInfo->pfnNextGetInstanceProcAddr; l->u.pLayerInfo = l->u.pLayerInfo->pNext;
    const char **names = calloc(c->enabledExtensionCount + 1, sizeof *names); unsigned n = 0, host = 0;
    for (unsigned i = 0; i < c->enabledExtensionCount; i++) { const char *s = c->ppEnabledExtensionNames[i]; host |= !strcmp(s, "VK_EXT_external_memory_host"); if (!strcmp(s, PLACE)) asked = 1; else names[n++] = s; }
    if (!host) names[n++] = "VK_EXT_external_memory_host";
    for (const Can *f = c->pNext; f; f = f->next) if (f->kind == CAN) on = f->placed;
    fprintf(stderr, "far: placed asked for %d, switched on %d\n", asked, on);
    VkDeviceCreateInfo d = *c; d.enabledExtensionCount = n; d.ppEnabledExtensionNames = names;
    VkResult r = ((PFN_vkCreateDevice)g(instance, "vkCreateDevice"))(p, &d, k, out); free(names); if (!r) dev = *out; return r;
}
static VkResult VKAPI_CALL allocate(VkDevice d, const VkMemoryAllocateInfo *c, const VkAllocationCallbacks *k, VkDeviceMemory *out) {
    size_t n = (c->allocationSize + 4095) & ~4095ull; int fd = memfd_create("far", 0); if (ftruncate(fd, n)) return VK_ERROR_OUT_OF_HOST_MEMORY;
    void *own = mmap(0, n, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0); if (own == MAP_FAILED) return VK_ERROR_OUT_OF_HOST_MEMORY;
    VkImportMemoryHostPointerInfoEXT i = {VK_STRUCTURE_TYPE_IMPORT_MEMORY_HOST_POINTER_INFO_EXT, c->pNext, VK_EXTERNAL_MEMORY_HANDLE_TYPE_HOST_ALLOCATION_BIT_EXT, own}; VkMemoryAllocateInfo a = *c; a.pNext = &i; a.allocationSize = n;
    VkResult r = NEXT_D(vkAllocateMemory)(d, &a, k, out); if (r) return r;
    pthread_mutex_lock(&one); for (int j = 0; j < N; j++) if (!all[j].m) { all[j].m = *out; all[j].fd = fd; all[j].n = n; all[j].own = own; all[j].at = 0; break; } pthread_mutex_unlock(&one); return r;
}
static int find(VkDeviceMemory m) { for (int j = 0; j < N; j++) if (all[j].m == m) return j; abort(); }
static void VKAPI_CALL unmap(VkDevice d, VkDeviceMemory m) {
    pthread_mutex_lock(&one); int j = find(m); void *at = all[j].at; all[j].at = 0; if (!at) abort();
    // (far up nothing is given back: a 32 bit program's own memory would end up there)
    if ((size_t)at >> 32) mmap(at, all[j].n, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE | MAP_FIXED, -1, 0); else munmap(at, all[j].n); pthread_mutex_unlock(&one);
}
static VkResult show(VkDeviceMemory m, VkDeviceSize offset, void *where, void **out) {
    static size_t up = 0x100000000000; static int said; pthread_mutex_lock(&one); int j = find(m); if (all[j].at) abort();
    if (!where) { where = (void *)up; up += all[j].n; } else if (!said) { said = 1; fprintf(stderr, "far: told where, %#zx\n", (size_t)where); }
    void *p = mmap(where, all[j].n, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_FIXED, all[j].fd, 0); all[j].at = p; pthread_mutex_unlock(&one); if (p == MAP_FAILED) return VK_ERROR_MEMORY_MAP_FAILED; *out = (char *)p + offset; return VK_SUCCESS;
}
static VkResult VKAPI_CALL map(VkDevice d, VkDeviceMemory m, VkDeviceSize offset, VkDeviceSize size, VkMemoryMapFlags f, void **out) { return show(m, offset, 0, out); }
static VkResult VKAPI_CALL map2(VkDevice d, const How *h, void **out) {
    void *at = 0; if (h->how & 1) { for (const Where *w = h->next; w; w = w->next) if (w->kind == WHERE) at = w->at; if (!at || (size_t)at & 4095 || h->offset || h->size != VK_WHOLE_SIZE) abort(); } return show(h->memory, h->offset, at, out);
}
static void VKAPI_CALL let_go(VkDevice d, VkDeviceMemory m, const VkAllocationCallbacks *k) { if (!m) return; int j = find(m); if (all[j].at) unmap(d, m); NEXT_D(vkFreeMemory)(d, m, k); pthread_mutex_lock(&one); munmap(all[j].own, all[j].n); close(all[j].fd); all[j].m = 0; pthread_mutex_unlock(&one); }

static PFN_vkVoidFunction VKAPI_CALL device_address(VkDevice d, const char *n);
static PFN_vkVoidFunction VKAPI_CALL instance_address(VkInstance i, const char *n);
static PFN_vkVoidFunction mine(const char *n) {
    static const struct { const char *n; void *f; } L[] = {{"vkGetInstanceProcAddr", instance_address}, {"vkGetDeviceProcAddr", device_address}, {"vkCreateInstance", create_instance}, {"vkEnumerateDeviceExtensionProperties", extensions}, {"vkGetPhysicalDeviceFeatures2", features}, {"vkGetPhysicalDeviceFeatures2KHR", features}, {"vkCreateDevice", create_device},
        {"vkAllocateMemory", allocate}, {"vkFreeMemory", let_go}, {"vkMapMemory", map}, {"vkUnmapMemory", unmap}, {"vkMapMemory2KHR", map2}, {"vkMapMemory2", map2}};
    for (unsigned k = 0; k < sizeof L / sizeof *L; k++) if (!strcmp(L[k].n, n)) return (PFN_vkVoidFunction)L[k].f; return 0;
}
static PFN_vkVoidFunction VKAPI_CALL device_address(VkDevice d, const char *n) { PFN_vkVoidFunction f = mine(n); return f && strcmp(n, "vkCreateDevice") ? f : gd(d, n); }
static PFN_vkVoidFunction VKAPI_CALL instance_address(VkInstance i, const char *n) { PFN_vkVoidFunction f = mine(n); return f ? f : gi ? gi(i, n) : 0; }
__attribute__((visibility("default"))) VkResult VKAPI_CALL vkNegotiateLoaderLayerInterfaceVersion(VkNegotiateLayerInterface *v) { v->loaderLayerInterfaceVersion = 2; v->pfnGetInstanceProcAddr = instance_address; v->pfnGetDeviceProcAddr = device_address; v->pfnGetPhysicalDeviceProcAddr = 0; return VK_SUCCESS; }
