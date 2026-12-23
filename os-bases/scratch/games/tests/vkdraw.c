/* Draws with Vulkan without a screen, and looks at what was drawn: a picture filled with one color, copied back to memory.
 * vkdraw          uses the first graphics card Vulkan offers; says its name, 0 when the color is right
 * Hearth's own check (checks.d/40-games.sh, tests.d/40-games.sh); built for 64-bit and 32-bit. */
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <vulkan/vulkan.h>
#define OK(x) do { VkResult r_ = (x); if (r_ != VK_SUCCESS) { printf("vkdraw: %s: %d\n", #x, r_); return 1; } } while (0)
enum { W = 64, H = 64 };
static VkPhysicalDeviceMemoryProperties mp;
static uint32_t mem(uint32_t bits, VkMemoryPropertyFlags want) {
  for (uint32_t i = 0; i < mp.memoryTypeCount; i++) if ((bits >> i & 1) && (mp.memoryTypes[i].propertyFlags & want) == want) return i;
  return 0;
}
int main(void) {
  VkInstance in; VkDevice d; VkPhysicalDevice pd; uint32_t n = 1;
  VkApplicationInfo ai = {.sType = VK_STRUCTURE_TYPE_APPLICATION_INFO, .apiVersion = VK_API_VERSION_1_1};
  VkInstanceCreateInfo ici = {.sType = VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO, .pApplicationInfo = &ai};
  OK(vkCreateInstance(&ici, NULL, &in));
  VkResult e = vkEnumeratePhysicalDevices(in, &n, &pd);
  if ((e != VK_SUCCESS && e != VK_INCOMPLETE) || n == 0) { printf("vkdraw: Vulkan offers no graphics card (%d)\n", e); return 2; }
  VkPhysicalDeviceProperties pp; vkGetPhysicalDeviceProperties(pd, &pp); vkGetPhysicalDeviceMemoryProperties(pd, &mp);
  VkQueueFamilyProperties qf[16]; uint32_t qn = 16, q = 0; vkGetPhysicalDeviceQueueFamilyProperties(pd, &qn, qf);
  while (q < qn && !(qf[q].queueFlags & VK_QUEUE_GRAPHICS_BIT)) q++;
  if (q == qn) { printf("vkdraw: %s has no graphics queue\n", pp.deviceName); return 1; }
  float pr = 1; VkDeviceQueueCreateInfo qi = {.sType = VK_STRUCTURE_TYPE_DEVICE_QUEUE_CREATE_INFO, .queueFamilyIndex = q, .queueCount = 1, .pQueuePriorities = &pr};
  VkDeviceCreateInfo di = {.sType = VK_STRUCTURE_TYPE_DEVICE_CREATE_INFO, .queueCreateInfoCount = 1, .pQueueCreateInfos = &qi};
  OK(vkCreateDevice(pd, &di, NULL, &d));
  VkQueue queue; vkGetDeviceQueue(d, q, 0, &queue);
  VkImage im; VkImageCreateInfo ii = {.sType = VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO, .imageType = VK_IMAGE_TYPE_2D, .format = VK_FORMAT_R8G8B8A8_UNORM, .extent = {W, H, 1},
    .mipLevels = 1, .arrayLayers = 1, .samples = VK_SAMPLE_COUNT_1_BIT, .tiling = VK_IMAGE_TILING_OPTIMAL, .usage = VK_IMAGE_USAGE_TRANSFER_DST_BIT | VK_IMAGE_USAGE_TRANSFER_SRC_BIT};
  OK(vkCreateImage(d, &ii, NULL, &im));
  VkMemoryRequirements r; VkDeviceMemory m1, m2; vkGetImageMemoryRequirements(d, im, &r);
  VkMemoryAllocateInfo ma = {.sType = VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO, .allocationSize = r.size, .memoryTypeIndex = mem(r.memoryTypeBits, VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT)};
  OK(vkAllocateMemory(d, &ma, NULL, &m1)); OK(vkBindImageMemory(d, im, m1, 0));
  VkBuffer b; VkBufferCreateInfo bi = {.sType = VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO, .size = W * H * 4, .usage = VK_BUFFER_USAGE_TRANSFER_DST_BIT};
  OK(vkCreateBuffer(d, &bi, NULL, &b)); vkGetBufferMemoryRequirements(d, b, &r);
  ma.allocationSize = r.size; ma.memoryTypeIndex = mem(r.memoryTypeBits, VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT);
  OK(vkAllocateMemory(d, &ma, NULL, &m2)); OK(vkBindBufferMemory(d, b, m2, 0));
  uint8_t *p; OK(vkMapMemory(d, m2, 0, VK_WHOLE_SIZE, 0, (void **)&p)); memset(p, 0, W * H * 4);
  VkCommandPool cp; VkCommandPoolCreateInfo ci = {.sType = VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO, .queueFamilyIndex = q};
  OK(vkCreateCommandPool(d, &ci, NULL, &cp));
  VkCommandBuffer c; VkCommandBufferAllocateInfo ca = {.sType = VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO, .commandPool = cp, .level = VK_COMMAND_BUFFER_LEVEL_PRIMARY, .commandBufferCount = 1};
  OK(vkAllocateCommandBuffers(d, &ca, &c));
  VkCommandBufferBeginInfo bg = {.sType = VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO}; OK(vkBeginCommandBuffer(c, &bg));
  VkImageSubresourceRange all = {VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1};
  VkImageMemoryBarrier ib = {.sType = VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER, .dstAccessMask = VK_ACCESS_TRANSFER_WRITE_BIT, .newLayout = VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
    .srcQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED, .dstQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED, .image = im, .subresourceRange = all};
  vkCmdPipelineBarrier(c, VK_PIPELINE_STAGE_TOP_OF_PIPE_BIT, VK_PIPELINE_STAGE_TRANSFER_BIT, 0, 0, NULL, 0, NULL, 1, &ib);
  VkClearColorValue col = {.float32 = {1.0f, 0.4f, 0.0f, 1.0f}}; /* Hearth's orange: 255 102 0 */
  vkCmdClearColorImage(c, im, VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, &col, 1, &all);
  ib.srcAccessMask = VK_ACCESS_TRANSFER_WRITE_BIT; ib.dstAccessMask = VK_ACCESS_TRANSFER_READ_BIT; ib.oldLayout = ib.newLayout; ib.newLayout = VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL;
  vkCmdPipelineBarrier(c, VK_PIPELINE_STAGE_TRANSFER_BIT, VK_PIPELINE_STAGE_TRANSFER_BIT, 0, 0, NULL, 0, NULL, 1, &ib);
  VkBufferImageCopy bc = {.imageSubresource = {VK_IMAGE_ASPECT_COLOR_BIT, 0, 0, 1}, .imageExtent = {W, H, 1}};
  vkCmdCopyImageToBuffer(c, im, VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL, b, 1, &bc);
  OK(vkEndCommandBuffer(c));
  VkSubmitInfo si = {.sType = VK_STRUCTURE_TYPE_SUBMIT_INFO, .commandBufferCount = 1, .pCommandBuffers = &c};
  OK(vkQueueSubmit(queue, 1, &si, VK_NULL_HANDLE)); OK(vkQueueWaitIdle(queue));
  const uint8_t *px = p + (H / 2 * W + W / 2) * 4;
  int good = px[0] == 255 && px[1] == 102 && px[2] == 0 && px[3] == 255;
  printf("vkdraw: %d-bit, on %s (Vulkan %u.%u): the middle is %u %u %u, %s\n", (int)sizeof(void *) * 8, pp.deviceName, VK_API_VERSION_MAJOR(pp.apiVersion), VK_API_VERSION_MINOR(pp.apiVersion), px[0], px[1], px[2], good ? "right" : "WRONG");
  return good ? 0 : 1;
}
