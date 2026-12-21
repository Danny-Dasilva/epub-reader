// Read-only Vulkan capability inventory. It does not create a VkDevice,
// Surface, swapchain, queue, or fence and does not test presentation.
#include <vulkan/vulkan.h>
#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int has_extension(const VkExtensionProperties *values, uint32_t count, const char *name) {
    for (uint32_t i = 0; i < count; ++i)
        if (strcmp(values[i].extensionName, name) == 0) return 1;
    return 0;
}

int main(void) {
    void *lib = dlopen("libvulkan.so", RTLD_NOW | RTLD_LOCAL);
    if (!lib) { fprintf(stderr, "Vulkan loader unavailable: %s\n", dlerror()); return 1; }
    PFN_vkGetInstanceProcAddr get = (PFN_vkGetInstanceProcAddr)dlsym(lib, "vkGetInstanceProcAddr");
    if (!get) { fprintf(stderr, "vkGetInstanceProcAddr unavailable\n"); dlclose(lib); return 1; }
    PFN_vkEnumerateInstanceExtensionProperties enum_instance = (void *)get(NULL, "vkEnumerateInstanceExtensionProperties");
    PFN_vkCreateInstance create = (void *)get(NULL, "vkCreateInstance");
    PFN_vkEnumerateInstanceVersion enum_version = (void *)get(NULL, "vkEnumerateInstanceVersion");
    uint32_t version = VK_API_VERSION_1_0, n = 0;
    if (!enum_instance || !create || (enum_version && enum_version(&version) != VK_SUCCESS) ||
        enum_instance(NULL, &n, NULL) != VK_SUCCESS || n > 4096) {
        fprintf(stderr, "instance capability query failed\n"); dlclose(lib); return 1;
    }
    VkExtensionProperties *instance_extensions = calloc(n ? n : 1, sizeof(*instance_extensions));
    if (!instance_extensions || enum_instance(NULL, &n, instance_extensions) != VK_SUCCESS) {
        fprintf(stderr, "instance extensions changed or allocation failed\n"); free(instance_extensions); dlclose(lib); return 1;
    }
    int props2_ext = has_extension(instance_extensions, n, VK_KHR_GET_PHYSICAL_DEVICE_PROPERTIES_2_EXTENSION_NAME);
    int surface = has_extension(instance_extensions, n, VK_KHR_SURFACE_EXTENSION_NAME);
    int surface_caps2 = has_extension(instance_extensions, n, VK_KHR_GET_SURFACE_CAPABILITIES_2_EXTENSION_NAME);
    int surface_maintenance = has_extension(instance_extensions, n, VK_EXT_SURFACE_MAINTENANCE_1_EXTENSION_NAME);
    printf("instance_api=%u.%u.%u surface=%d surface_capabilities2=%d surface_maintenance1_ext=%d properties2_ext=%d\n",
           VK_API_VERSION_MAJOR(version), VK_API_VERSION_MINOR(version), VK_API_VERSION_PATCH(version),
           surface, surface_caps2, surface_maintenance, props2_ext);
    free(instance_extensions);
    const char *extensions[] = { VK_KHR_GET_PHYSICAL_DEVICE_PROPERTIES_2_EXTENSION_NAME };
    VkApplicationInfo app = { .sType = VK_STRUCTURE_TYPE_APPLICATION_INFO,
        .pApplicationName = "Narrator capability probe", .apiVersion = version >= VK_API_VERSION_1_1 ? VK_API_VERSION_1_1 : VK_API_VERSION_1_0 };
    VkInstanceCreateInfo info = { .sType = VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO,
        .pApplicationInfo = &app, .enabledExtensionCount = props2_ext ? 1u : 0u,
        .ppEnabledExtensionNames = props2_ext ? extensions : NULL };
    VkInstance instance = VK_NULL_HANDLE;
    if (create(&info, NULL, &instance) != VK_SUCCESS) {
        fprintf(stderr, "instance creation failed\n"); dlclose(lib); return 1;
    }
    PFN_vkDestroyInstance destroy = (void *)get(instance, "vkDestroyInstance");
    PFN_vkEnumeratePhysicalDevices enumerate = (void *)get(instance, "vkEnumeratePhysicalDevices");
    PFN_vkGetPhysicalDeviceProperties properties = (void *)get(instance, "vkGetPhysicalDeviceProperties");
    PFN_vkEnumerateDeviceExtensionProperties enum_device = (void *)get(instance, "vkEnumerateDeviceExtensionProperties");
    PFN_vkGetPhysicalDeviceFeatures2 features = (void *)get(instance, "vkGetPhysicalDeviceFeatures2");
    PFN_vkGetPhysicalDeviceFeatures2KHR features_khr = (void *)get(instance, "vkGetPhysicalDeviceFeatures2KHR");
    int status = 1;
    uint32_t count = 0;
    VkPhysicalDevice *devices = NULL;
    if (!destroy || !enumerate || !properties || !enum_device ||
        enumerate(instance, &count, NULL) != VK_SUCCESS || count > 256) goto done;
    devices = calloc(count ? count : 1, sizeof(*devices));
    if (!devices || enumerate(instance, &count, devices) != VK_SUCCESS) goto done;
    printf("physical_devices=%u\n", count);
    for (uint32_t i = 0; i < count; ++i) {
        VkPhysicalDeviceProperties p;
        properties(devices[i], &p);
        uint32_t m = 0;
        if (enum_device(devices[i], NULL, &m, NULL) != VK_SUCCESS || m > 4096) goto done;
        VkExtensionProperties *ext = calloc(m ? m : 1, sizeof(*ext));
        if (!ext || enum_device(devices[i], NULL, &m, ext) != VK_SUCCESS) { free(ext); goto done; }
        int swapchain = has_extension(ext, m, VK_KHR_SWAPCHAIN_EXTENSION_NAME);
        int maintenance = has_extension(ext, m, VK_EXT_SWAPCHAIN_MAINTENANCE_1_EXTENSION_NAME);
        free(ext);
        int feature = -1; // -1: not queried; this is not a supported-feature claim.
        if (maintenance && ((p.apiVersion >= VK_API_VERSION_1_1 && features) || (props2_ext && features_khr))) {
            VkPhysicalDeviceSwapchainMaintenance1FeaturesEXT maint = {
                .sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SWAPCHAIN_MAINTENANCE_1_FEATURES_EXT };
            VkPhysicalDeviceFeatures2 result = { .sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_FEATURES_2, .pNext = &maint };
            if (p.apiVersion >= VK_API_VERSION_1_1 && features) features(devices[i], &result);
            else features_khr(devices[i], &result);
            feature = maint.swapchainMaintenance1 ? 1 : 0;
        }
        printf("device[%u]=%s api=%u.%u.%u swapchain=%d maintenance1_ext=%d maintenance1_feature=%d\n",
               i, p.deviceName, VK_API_VERSION_MAJOR(p.apiVersion), VK_API_VERSION_MINOR(p.apiVersion),
               VK_API_VERSION_PATCH(p.apiVersion), swapchain, maintenance, feature);
    }
    status = 0;
done:
    if (status) fprintf(stderr, "physical device query failed or enumeration changed\n");
    free(devices);
    if (destroy) destroy(instance, NULL);
    dlclose(lib);
    return status;
}
