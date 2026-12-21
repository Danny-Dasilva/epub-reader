// Isolated SurfaceView probe. Queue three independently fenced presents before
// waiting for completion. It does not test the reader or physical display.
#ifdef PROBE_XCB
#define VK_USE_PLATFORM_XCB_KHR 1
#else
#define VK_USE_PLATFORM_ANDROID_KHR 1
#endif
#include <vulkan/vulkan.h>
#ifndef PROBE_XCB
#include <android/native_window_jni.h>
#include <android/log.h>
#include <jni.h>
#endif
#include <stdint.h>
#include <stdlib.h>
#include <unistd.h>

#ifdef PROBE_XCB
#include <stdio.h>
#define LOG(...) do { printf(__VA_ARGS__); putchar('\n'); fflush(stdout); } while (0)
#else
#define LOG(...) __android_log_print(ANDROID_LOG_INFO, "VkRetire", __VA_ARGS__)
#endif
// Failure deliberately terminates only this diagnostic process. Do not claim
// that an unsignalled fence or error makes Android surface destruction safe.
#define REQUIRE(call) do { VkResult r_ = (call); if (r_ != VK_SUCCESS) { \
    LOG("cycle=%d failure=%s result=%d; exiting without teardown", cycle, #call, r_); _exit(40); } } while (0)
#define ENSURE(cond) do { if (!(cond)) { \
    LOG("cycle=%d failure=%s; exiting without teardown", cycle, #cond); _exit(41); } } while (0)

#ifdef PROBE_XCB
static int runPresent(int cycle) {
    int screen_number=0;
    xcb_connection_t *connection=xcb_connect(NULL, &screen_number);
    ENSURE(connection && !xcb_connection_has_error(connection));
    xcb_screen_iterator_t screen=xcb_setup_roots_iterator(xcb_get_setup(connection));
    for (int i=0; i<screen_number && screen.rem; i++) xcb_screen_next(&screen);
    ENSURE(screen.rem && screen.data);
    xcb_window_t window=xcb_generate_id(connection);
    xcb_create_window(connection, XCB_COPY_FROM_PARENT, window, screen.data->root,
        0, 0, 256, 256, 0, XCB_WINDOW_CLASS_INPUT_OUTPUT, screen.data->root_visual, 0, NULL);
    xcb_map_window(connection, window); xcb_flush(connection);
    const char *platform_ext=VK_KHR_XCB_SURFACE_EXTENSION_NAME;
#else
JNIEXPORT jint JNICALL Java_app_narrator_vkretire_MainActivity_runPresent(
    JNIEnv *env, jclass klass, jobject java_surface, jint cycle) {
    (void)klass;
    ANativeWindow *window = ANativeWindow_fromSurface(env, java_surface);
    ENSURE(window != NULL);
    const char *platform_ext=VK_KHR_ANDROID_SURFACE_EXTENSION_NAME;
#endif
    const char *instance_ext[] = { VK_KHR_SURFACE_EXTENSION_NAME, platform_ext,
        VK_KHR_GET_SURFACE_CAPABILITIES_2_EXTENSION_NAME, VK_EXT_SURFACE_MAINTENANCE_1_EXTENSION_NAME };
    VkApplicationInfo app = { .sType=VK_STRUCTURE_TYPE_APPLICATION_INFO,
        .pApplicationName="Isolated retirement probe", .apiVersion=VK_API_VERSION_1_1 };
    VkInstanceCreateInfo ici = { .sType=VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO, .pApplicationInfo=&app,
        .enabledExtensionCount=4, .ppEnabledExtensionNames=instance_ext };
    VkInstance instance; REQUIRE(vkCreateInstance(&ici, NULL, &instance));
    VkSurfaceKHR surface;
#ifdef PROBE_XCB
    VkXcbSurfaceCreateInfoKHR asci = { .sType=VK_STRUCTURE_TYPE_XCB_SURFACE_CREATE_INFO_KHR, .connection=connection, .window=window };
    REQUIRE(vkCreateXcbSurfaceKHR(instance, &asci, NULL, &surface));
#else
    VkAndroidSurfaceCreateInfoKHR asci = { .sType=VK_STRUCTURE_TYPE_ANDROID_SURFACE_CREATE_INFO_KHR, .window=window };
    REQUIRE(vkCreateAndroidSurfaceKHR(instance, &asci, NULL, &surface));
#endif
    uint32_t device_count=0; REQUIRE(vkEnumeratePhysicalDevices(instance, &device_count, NULL));
    ENSURE(device_count > 0 && device_count < 128);
    VkPhysicalDevice *devices=calloc(device_count, sizeof(*devices)); ENSURE(devices);
    REQUIRE(vkEnumeratePhysicalDevices(instance, &device_count, devices));
    VkPhysicalDevice physical=devices[0]; free(devices);
    VkPhysicalDeviceProperties props; vkGetPhysicalDeviceProperties(physical, &props);
    LOG("cycle=%d device=%s", cycle, props.deviceName);
    VkPhysicalDeviceSwapchainMaintenance1FeaturesEXT supported = {
        .sType=VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SWAPCHAIN_MAINTENANCE_1_FEATURES_EXT };
    VkPhysicalDeviceFeatures2 features = { .sType=VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_FEATURES_2, .pNext=&supported };
    vkGetPhysicalDeviceFeatures2(physical, &features);
    ENSURE(supported.swapchainMaintenance1);
    uint32_t count=0; vkGetPhysicalDeviceQueueFamilyProperties(physical, &count, NULL);
    ENSURE(count > 0 && count < 1024);
    VkQueueFamilyProperties *families=calloc(count, sizeof(*families)); ENSURE(families);
    vkGetPhysicalDeviceQueueFamilyProperties(physical, &count, families);
    uint32_t family=UINT32_MAX;
    for (uint32_t i=0; i<count; i++) {
        VkBool32 can_present=VK_FALSE; REQUIRE(vkGetPhysicalDeviceSurfaceSupportKHR(physical, i, surface, &can_present));
        if (can_present && families[i].queueCount && (families[i].queueFlags & VK_QUEUE_GRAPHICS_BIT)) { family=i; break; }
    }
    free(families); ENSURE(family != UINT32_MAX);
    float priority=1.f;
    VkDeviceQueueCreateInfo qci = { .sType=VK_STRUCTURE_TYPE_DEVICE_QUEUE_CREATE_INFO,
        .queueFamilyIndex=family, .queueCount=1, .pQueuePriorities=&priority };
    const char *devext[] = { VK_KHR_SWAPCHAIN_EXTENSION_NAME, VK_EXT_SWAPCHAIN_MAINTENANCE_1_EXTENSION_NAME };
    VkPhysicalDeviceSwapchainMaintenance1FeaturesEXT enabled = {
        .sType=VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SWAPCHAIN_MAINTENANCE_1_FEATURES_EXT, .swapchainMaintenance1=VK_TRUE };
    VkDeviceCreateInfo dci = { .sType=VK_STRUCTURE_TYPE_DEVICE_CREATE_INFO, .pNext=&enabled,
        .queueCreateInfoCount=1, .pQueueCreateInfos=&qci, .enabledExtensionCount=2, .ppEnabledExtensionNames=devext };
    VkDevice device; REQUIRE(vkCreateDevice(physical, &dci, NULL, &device));
    VkQueue queue; vkGetDeviceQueue(device, family, 0, &queue); ENSURE(queue);
    VkSurfaceCapabilitiesKHR caps; REQUIRE(vkGetPhysicalDeviceSurfaceCapabilitiesKHR(physical, surface, &caps));
    uint32_t format_count=0; REQUIRE(vkGetPhysicalDeviceSurfaceFormatsKHR(physical, surface, &format_count, NULL));
    ENSURE(format_count > 0 && format_count < 1024);
    VkSurfaceFormatKHR *formats=calloc(format_count, sizeof(*formats)); ENSURE(formats);
    REQUIRE(vkGetPhysicalDeviceSurfaceFormatsKHR(physical, surface, &format_count, formats));
    VkSurfaceFormatKHR format=formats[0]; free(formats);
    if (format.format == VK_FORMAT_UNDEFINED) format.format=VK_FORMAT_B8G8R8A8_UNORM;
    ENSURE(caps.currentExtent.width != UINT32_MAX && caps.currentExtent.width && caps.currentExtent.height);
    ENSURE(caps.supportedUsageFlags & VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT);
    VkCompositeAlphaFlagBitsKHR alpha = VK_COMPOSITE_ALPHA_OPAQUE_BIT_KHR;
    if (!(caps.supportedCompositeAlpha & alpha)) {
        alpha=(VkCompositeAlphaFlagBitsKHR)(caps.supportedCompositeAlpha & (~caps.supportedCompositeAlpha + 1u));
    }
    ENSURE(alpha);
    uint32_t images_wanted=caps.minImageCount+1;
    if (caps.maxImageCount && images_wanted>caps.maxImageCount) images_wanted=caps.maxImageCount;
    VkSwapchainCreateInfoKHR sci = { .sType=VK_STRUCTURE_TYPE_SWAPCHAIN_CREATE_INFO_KHR,
        .surface=surface, .minImageCount=images_wanted, .imageFormat=format.format, .imageColorSpace=format.colorSpace,
        .imageExtent=caps.currentExtent, .imageArrayLayers=1, .imageUsage=VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT,
        .imageSharingMode=VK_SHARING_MODE_EXCLUSIVE, .preTransform=caps.currentTransform,
        .compositeAlpha=alpha, .presentMode=VK_PRESENT_MODE_FIFO_KHR, .clipped=VK_TRUE };
    VkSwapchainKHR swapchain; REQUIRE(vkCreateSwapchainKHR(device, &sci, NULL, &swapchain));
    uint32_t image_count=0; REQUIRE(vkGetSwapchainImagesKHR(device, swapchain, &image_count, NULL));
    ENSURE(image_count > 0 && image_count < 1024);
    VkImage *images=calloc(image_count, sizeof(*images)); ENSURE(images);
    REQUIRE(vkGetSwapchainImagesKHR(device, swapchain, &image_count, images));
    enum { PRESENT_COUNT = 3 };
    VkSemaphoreCreateInfo semci = { .sType=VK_STRUCTURE_TYPE_SEMAPHORE_CREATE_INFO };
    VkFenceCreateInfo fci = { .sType=VK_STRUCTURE_TYPE_FENCE_CREATE_INFO };
    VkSemaphore acquired[PRESENT_COUNT], rendered[PRESENT_COUNT];
    VkFence submitted[PRESENT_COUNT], presented[PRESENT_COUNT];
    VkCommandPoolCreateInfo pci = { .sType=VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO, .queueFamilyIndex=family };
    VkCommandPool pool; REQUIRE(vkCreateCommandPool(device, &pci, NULL, &pool));
    VkCommandBufferAllocateInfo ai = { .sType=VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO,
        .commandPool=pool, .level=VK_COMMAND_BUFFER_LEVEL_PRIMARY, .commandBufferCount=PRESENT_COUNT };
    VkCommandBuffer commands[PRESENT_COUNT]; REQUIRE(vkAllocateCommandBuffers(device, &ai, commands));
    int simultaneous_pending = 0;
    for (int n=0; n<PRESENT_COUNT; n++) {
        REQUIRE(vkCreateSemaphore(device, &semci, NULL, &acquired[n]));
        REQUIRE(vkCreateSemaphore(device, &semci, NULL, &rendered[n]));
        REQUIRE(vkCreateFence(device, &fci, NULL, &submitted[n]));
        REQUIRE(vkCreateFence(device, &fci, NULL, &presented[n]));
        uint32_t image_index=0;
        REQUIRE(vkAcquireNextImageKHR(device, swapchain, UINT64_C(5000000000), acquired[n], VK_NULL_HANDLE, &image_index));
        ENSURE(image_index < image_count);
        VkCommandBufferBeginInfo bi = { .sType=VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO, .flags=VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT };
        REQUIRE(vkBeginCommandBuffer(commands[n], &bi));
        VkImageMemoryBarrier barrier = { .sType=VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER,
            .oldLayout=VK_IMAGE_LAYOUT_UNDEFINED, .newLayout=VK_IMAGE_LAYOUT_PRESENT_SRC_KHR,
            .srcQueueFamilyIndex=VK_QUEUE_FAMILY_IGNORED, .dstQueueFamilyIndex=VK_QUEUE_FAMILY_IGNORED,
            .image=images[image_index], .subresourceRange={VK_IMAGE_ASPECT_COLOR_BIT,0,1,0,1} };
        vkCmdPipelineBarrier(commands[n], VK_PIPELINE_STAGE_TOP_OF_PIPE_BIT, VK_PIPELINE_STAGE_BOTTOM_OF_PIPE_BIT,
            0, 0, NULL, 0, NULL, 1, &barrier);
        REQUIRE(vkEndCommandBuffer(commands[n]));
        VkPipelineStageFlags stage=VK_PIPELINE_STAGE_ALL_COMMANDS_BIT;
        VkSubmitInfo submit = { .sType=VK_STRUCTURE_TYPE_SUBMIT_INFO, .waitSemaphoreCount=1,
            .pWaitSemaphores=&acquired[n], .pWaitDstStageMask=&stage, .commandBufferCount=1,
            .pCommandBuffers=&commands[n], .signalSemaphoreCount=1, .pSignalSemaphores=&rendered[n] };
        REQUIRE(vkQueueSubmit(queue, 1, &submit, submitted[n]));
        VkSwapchainPresentFenceInfoEXT pfi = { .sType=VK_STRUCTURE_TYPE_SWAPCHAIN_PRESENT_FENCE_INFO_EXT,
            .swapchainCount=1, .pFences=&presented[n] };
        VkPresentInfoKHR pi = { .sType=VK_STRUCTURE_TYPE_PRESENT_INFO_KHR, .pNext=&pfi,
            .waitSemaphoreCount=1, .pWaitSemaphores=&rendered[n], .swapchainCount=1,
            .pSwapchains=&swapchain, .pImageIndices=&image_index };
        REQUIRE(vkQueuePresentKHR(queue, &pi));
        // A zero-time wait-any timeout establishes all these present fences
        // were unsignalled at that call; separate status reads cannot do so.
        VkResult pending = vkWaitForFences(device, (uint32_t)n+1, presented, VK_FALSE, 0);
        ENSURE(pending == VK_SUCCESS || pending == VK_TIMEOUT);
        if (n >= 1 && pending == VK_TIMEOUT) simultaneous_pending = n+1;
        LOG("cycle=%d present=%d image=%u all_pending=%d", cycle, n+1, image_index, pending == VK_TIMEOUT);
    }
    LOG("cycle=%d all_presents_queued simultaneous_pending=%d", cycle, simultaneous_pending);
    REQUIRE(vkWaitForFences(device, PRESENT_COUNT, submitted, VK_TRUE, UINT64_C(5000000000)));
    REQUIRE(vkWaitForFences(device, PRESENT_COUNT, presented, VK_TRUE, UINT64_C(5000000000)));
    LOG("cycle=%d all_submit_and_present_fences_signaled", cycle);
    vkDestroySwapchainKHR(device, swapchain, NULL);
    for (int n=0; n<PRESENT_COUNT; n++) {
        vkDestroyFence(device, presented[n], NULL); vkDestroyFence(device, submitted[n], NULL);
        vkDestroySemaphore(device, rendered[n], NULL); vkDestroySemaphore(device, acquired[n], NULL);
    }
    vkDestroyCommandPool(device, pool, NULL); free(images);
    vkDestroyDevice(device, NULL); vkDestroySurfaceKHR(instance, surface, NULL);
    vkDestroyInstance(instance, NULL);
#ifdef PROBE_XCB
    xcb_destroy_window(connection, window); xcb_flush(connection); xcb_disconnect(connection);
#else
    ANativeWindow_release(window);
#endif
    LOG("cycle=%d destroyed_after_fences", cycle);
    return 0;
}

#ifdef PROBE_XCB
int main(void) {
    for (int cycle=1; cycle<=3; cycle++) if (runPresent(cycle)) return 1;
    LOG("COMPLETE cycles=3");
    return 0;
}
#endif
