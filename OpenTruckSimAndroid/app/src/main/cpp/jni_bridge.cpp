#include <android/native_window_jni.h>
#include <jni.h>

#include <cstddef>
#include <cstdint>
#include <cstring>
#include <string>

extern "C" {
int ots_probe_vulkan(void* window, char* out_buf, size_t out_len);
int ots_probe_game_dir(const char* path, char* out_buf, size_t out_len);
int ots_bc_fallback_selftest(char* out_buf, size_t out_len);
int ots_inspect_formats(const char* path, char* out_buf, size_t out_len);
int ots_export_fixture(const char* path, const char* fallback_dir, char* out_buf, size_t out_len);
int ots_export_truck_fixture(const char* path, const char* fallback_dir, char* out_buf, size_t out_len);
int ots_test_full_renderer(void* window, unsigned int width, unsigned int height, char* out_buf, size_t out_len);
void* ots_world_start(const char* game_dir, const char* cache_dir, void* window, unsigned int width, unsigned int height, char* out_buf, size_t out_len);
void* ots_world_start_ex(const char* game_dir, const char* cache_dir, const char* truck_id, const char* start_city, void* window, unsigned int width, unsigned int height, unsigned int res_scale, unsigned int preset, unsigned int sector_limit, unsigned int ai_count, float fov_deg, float steer_sens, char* out_buf, size_t out_len);
int ots_discover_trucks(const char* game_dir, char* out_buf, size_t out_len);
int ots_extract_ui_assets(const char* game_dir, const char* out_dir, char* out_buf, size_t out_len);
unsigned char* ots_load_menu_bg_rgba(const char* game_dir, unsigned int* out_w, unsigned int* out_h, size_t* out_len, char* out_path, size_t out_path_len);
unsigned char* ots_load_world_map_rgba(const char* game_dir, unsigned int* out_w, unsigned int* out_h, float* out_center_x, float* out_center_z, float* out_half_size, size_t* out_len);
int ots_missing_texture_paths(char* out_buf, size_t out_len);
void ots_free_bytes(unsigned char* ptr, size_t len);
int ots_export_ui_fixture(const char* game_dir, const char* fallback_dir, char* out_buf, size_t out_len);
int ots_list_cities(const char* game_dir, char* out_buf, size_t out_len);
int ots_list_jobs(const char* game_dir, char* out_buf, size_t out_len);
int ots_world_step(void* handle, float fwd, float strafe, float lift, float dyaw, float dpitch, float dt, char* out_buf, size_t out_len);
void ots_world_input(void* handle, float throttle, float brake, float steer, int cam_mode);
void ots_world_set_gear(void* handle, int gear_sel, int park_brake);
void ots_world_audio_state(void* handle, float* out_rpm, float* out_throttle);
int ots_world_cycle_job(void* handle, char* out_buf, size_t out_len);
int ots_world_set_job(void* handle, int job_idx, char* out_buf, size_t out_len);
int ots_world_cycle_city(void* handle, char* out_buf, size_t out_len);
int ots_world_minimap(void* handle, char* out_buf, size_t out_len);
int ots_world_teleport_city(void* handle, const char* city_name, char* out_buf, size_t out_len);
void ots_world_apply_settings(void* handle, float fov_deg, float steer_sens, unsigned int sector_limit, unsigned int ai_count);
void ots_world_resize(void* handle, unsigned int width, unsigned int height);
void ots_world_stop(void* handle);
void* ots_menu_start(const char* game_dir, const char* cache_dir, const char* truck_id, const char* paint_finish, void* window, unsigned int width, unsigned int height, char* out_buf, size_t out_len);
void ots_menu_set_camera(void* handle, float yaw_deg, float pitch_deg, float dist);
int ots_menu_step(void* handle, float dt);
void ots_menu_stop(void* handle);
}

extern "C" JNIEXPORT jstring JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeProbeVulkan(
    JNIEnv* env, jobject /*thiz*/, jobject surface) {
    ANativeWindow* window = surface ? ANativeWindow_fromSurface(env, surface) : nullptr;
    char buf[2048] = {0};
    ots_probe_vulkan(window, buf, sizeof(buf));
    if (window) ANativeWindow_release(window);
    return env->NewStringUTF(buf);
}

extern "C" JNIEXPORT jstring JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeProbeGameDir(
    JNIEnv* env, jobject /*thiz*/, jstring jpath) {
    const char* path = jpath ? env->GetStringUTFChars(jpath, nullptr) : nullptr;
    char buf[2048] = {0};
    ots_probe_game_dir(path, buf, sizeof(buf));
    if (path) env->ReleaseStringUTFChars(jpath, path);
    return env->NewStringUTF(buf);
}

extern "C" JNIEXPORT jstring JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeBcSelfTest(
    JNIEnv* env, jobject /*thiz*/) {
    char buf[256] = {0};
    ots_bc_fallback_selftest(buf, sizeof(buf));
    return env->NewStringUTF(buf);
}

extern "C" JNIEXPORT jstring JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeInspectFormats(
    JNIEnv* env, jobject /*thiz*/, jstring jpath) {
    const char* path = jpath ? env->GetStringUTFChars(jpath, nullptr) : nullptr;
    char buf[8192] = {0};
    ots_inspect_formats(path, buf, sizeof(buf));
    if (path) env->ReleaseStringUTFChars(jpath, path);
    return env->NewStringUTF(buf);
}

extern "C" JNIEXPORT jstring JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeExportFixture(
    JNIEnv* env, jobject /*thiz*/, jstring jpath, jstring jfallback) {
    const char* path = jpath ? env->GetStringUTFChars(jpath, nullptr) : nullptr;
    const char* fallback = jfallback ? env->GetStringUTFChars(jfallback, nullptr) : nullptr;
    char buf[4096] = {0};
    ots_export_fixture(path, fallback, buf, sizeof(buf));
    if (path) env->ReleaseStringUTFChars(jpath, path);
    if (fallback) env->ReleaseStringUTFChars(jfallback, fallback);
    return env->NewStringUTF(buf);
}

extern "C" JNIEXPORT jstring JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeExportTruckFixture(
    JNIEnv* env, jobject /*thiz*/, jstring jpath, jstring jfallback) {
    const char* path = jpath ? env->GetStringUTFChars(jpath, nullptr) : nullptr;
    const char* fallback = jfallback ? env->GetStringUTFChars(jfallback, nullptr) : nullptr;
    char buf[4096] = {0};
    ots_export_truck_fixture(path, fallback, buf, sizeof(buf));
    if (path) env->ReleaseStringUTFChars(jpath, path);
    if (fallback) env->ReleaseStringUTFChars(jfallback, fallback);
    return env->NewStringUTF(buf);
}

extern "C" JNIEXPORT jstring JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeTestFullRenderer(
    JNIEnv* env, jobject /*thiz*/, jobject surface, jint width, jint height) {
    ANativeWindow* window = surface ? ANativeWindow_fromSurface(env, surface) : nullptr;
    char buf[2048] = {0};
    ots_test_full_renderer(window, static_cast<unsigned int>(width), static_cast<unsigned int>(height), buf, sizeof(buf));
    if (window) ANativeWindow_release(window);
    return env->NewStringUTF(buf);
}

extern "C" JNIEXPORT jlong JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeWorldStart(
    JNIEnv* env, jobject /*thiz*/, jstring jgame, jstring jcache, jobject surface, jint width, jint height, jobjectArray outMsg) {
    const char* game = jgame ? env->GetStringUTFChars(jgame, nullptr) : nullptr;
    const char* cache = jcache ? env->GetStringUTFChars(jcache, nullptr) : nullptr;
    ANativeWindow* window = surface ? ANativeWindow_fromSurface(env, surface) : nullptr;
    char buf[4096] = {0};
    void* handle = ots_world_start(
        game, cache, window, static_cast<unsigned int>(width), static_cast<unsigned int>(height), buf, sizeof(buf));
    // Note: keep window ref only until stop or rely on SurfaceHolder lifetime? ANativeWindow_acquire keeps it valid while surface lives.
    if (window) ANativeWindow_release(window);
    if (game) env->ReleaseStringUTFChars(jgame, game);
    if (cache) env->ReleaseStringUTFChars(jcache, cache);
    if (outMsg && env->GetArrayLength(outMsg) > 0) {
        env->SetObjectArrayElement(outMsg, 0, env->NewStringUTF(buf));
    }
    return static_cast<jlong>(reinterpret_cast<uintptr_t>(handle));
}

extern "C" JNIEXPORT jstring JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeWorldStep(
    JNIEnv* env, jobject /*thiz*/, jlong handle, jfloat fwd, jfloat strafe, jfloat lift, jfloat dyaw, jfloat dpitch, jfloat dt) {
    char buf[1536] = {0};
    void* ptr = reinterpret_cast<void*>(static_cast<uintptr_t>(handle));
    ots_world_step(ptr, fwd, strafe, lift, dyaw, dpitch, dt, buf, sizeof(buf));
    return env->NewStringUTF(buf);
}

extern "C" JNIEXPORT void JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeWorldInput(
    JNIEnv* /*env*/, jobject /*thiz*/, jlong handle, jfloat throttle, jfloat brake, jfloat steer, jint cam_mode) {
    void* ptr = reinterpret_cast<void*>(static_cast<uintptr_t>(handle));
    ots_world_input(ptr, throttle, brake, steer, cam_mode);
}

extern "C" JNIEXPORT void JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeWorldSetGear(
    JNIEnv* /*env*/, jobject /*thiz*/, jlong handle, jint gear_sel, jint park_brake) {
    void* ptr = reinterpret_cast<void*>(static_cast<uintptr_t>(handle));
    ots_world_set_gear(ptr, gear_sel, park_brake);
}

extern "C" JNIEXPORT void JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeWorldAudioState(
    JNIEnv* env, jobject /*thiz*/, jlong handle, jfloatArray outState) {
    if (!outState || env->GetArrayLength(outState) < 2) return;
    float vals[2] = {650.0f, 0.0f};
    void* ptr = reinterpret_cast<void*>(static_cast<uintptr_t>(handle));
    ots_world_audio_state(ptr, &vals[0], &vals[1]);
    env->SetFloatArrayRegion(outState, 0, 2, vals);
}

extern "C" JNIEXPORT jstring JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeWorldCycleJob(
    JNIEnv* env, jobject /*thiz*/, jlong handle) {
    char buf[512] = {0};
    void* ptr = reinterpret_cast<void*>(static_cast<uintptr_t>(handle));
    ots_world_cycle_job(ptr, buf, sizeof(buf));
    return env->NewStringUTF(buf);
}

extern "C" JNIEXPORT jstring JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeWorldCycleCity(
    JNIEnv* env, jobject /*thiz*/, jlong handle) {
    char buf[512] = {0};
    void* ptr = reinterpret_cast<void*>(static_cast<uintptr_t>(handle));
    ots_world_cycle_city(ptr, buf, sizeof(buf));
    return env->NewStringUTF(buf);
}

extern "C" JNIEXPORT jstring JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeWorldMinimap(
    JNIEnv* env, jobject /*thiz*/, jlong handle) {
    std::string buf(32768, '\0');
    void* ptr = reinterpret_cast<void*>(static_cast<uintptr_t>(handle));
    ots_world_minimap(ptr, buf.data(), buf.size());
    return env->NewStringUTF(buf.c_str());
}

extern "C" JNIEXPORT void JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeWorldResize(
    JNIEnv* /*env*/, jobject /*thiz*/, jlong handle, jint width, jint height) {
    void* ptr = reinterpret_cast<void*>(static_cast<uintptr_t>(handle));
    ots_world_resize(ptr, static_cast<unsigned int>(width), static_cast<unsigned int>(height));
}

extern "C" JNIEXPORT void JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeWorldStop(
    JNIEnv* /*env*/, jobject /*thiz*/, jlong handle) {
    void* ptr = reinterpret_cast<void*>(static_cast<uintptr_t>(handle));
    ots_world_stop(ptr);
}

extern "C" JNIEXPORT jlong JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeMenuStart(
    JNIEnv* env, jobject /*thiz*/, jstring jgame, jstring jcache, jstring jtruck, jstring jpaint,
    jobject surface, jint width, jint height, jobjectArray outMsg) {
    const char* g = jgame ? env->GetStringUTFChars(jgame, nullptr) : nullptr;
    const char* c = jcache ? env->GetStringUTFChars(jcache, nullptr) : nullptr;
    const char* t = jtruck ? env->GetStringUTFChars(jtruck, nullptr) : nullptr;
    const char* paint = jpaint ? env->GetStringUTFChars(jpaint, nullptr) : nullptr;
    ANativeWindow* window = surface ? ANativeWindow_fromSurface(env, surface) : nullptr;
    char buf[2048] = {0};
    void* handle = ots_menu_start(
        g, c, t, paint, window, static_cast<unsigned int>(width), static_cast<unsigned int>(height),
        buf, sizeof(buf));
    if (window) ANativeWindow_release(window);
    if (g) env->ReleaseStringUTFChars(jgame, g);
    if (c) env->ReleaseStringUTFChars(jcache, c);
    if (t) env->ReleaseStringUTFChars(jtruck, t);
    if (paint) env->ReleaseStringUTFChars(jpaint, paint);
    if (outMsg && env->GetArrayLength(outMsg) > 0) {
        jstring msg = env->NewStringUTF(buf);
        if (msg) {
            env->SetObjectArrayElement(outMsg, 0, msg);
            env->DeleteLocalRef(msg);
        }
    }
    return static_cast<jlong>(reinterpret_cast<uintptr_t>(handle));
}

extern "C" JNIEXPORT void JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeMenuSetCamera(
    JNIEnv* /*env*/, jobject /*thiz*/, jlong handle, jfloat yawDeg, jfloat pitchDeg, jfloat dist) {
    void* ptr = reinterpret_cast<void*>(static_cast<uintptr_t>(handle));
    ots_menu_set_camera(ptr, yawDeg, pitchDeg, dist);
}

extern "C" JNIEXPORT jint JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeMenuStep(
    JNIEnv* /*env*/, jobject /*thiz*/, jlong handle, jfloat dt) {
    void* ptr = reinterpret_cast<void*>(static_cast<uintptr_t>(handle));
    return ots_menu_step(ptr, dt);
}

extern "C" JNIEXPORT void JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeMenuStop(
    JNIEnv* /*env*/, jobject /*thiz*/, jlong handle) {
    void* ptr = reinterpret_cast<void*>(static_cast<uintptr_t>(handle));
    ots_menu_stop(ptr);
}

extern "C" JNIEXPORT jlong JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeWorldStartEx(
    JNIEnv* env, jobject /*thiz*/, jstring jgame, jstring jcache, jstring jtruck, jstring jcity,
    jobject surface, jint width, jint height, jint resScale, jint preset, jint sectorLimit,
    jint aiCount, jfloat fovDeg, jfloat steerSens, jobjectArray outMsg) {
    const char* game = jgame ? env->GetStringUTFChars(jgame, nullptr) : nullptr;
    const char* cache = jcache ? env->GetStringUTFChars(jcache, nullptr) : nullptr;
    const char* truck = jtruck ? env->GetStringUTFChars(jtruck, nullptr) : nullptr;
    const char* city = jcity ? env->GetStringUTFChars(jcity, nullptr) : nullptr;
    ANativeWindow* window = surface ? ANativeWindow_fromSurface(env, surface) : nullptr;
    char buf[4096] = {0};
    void* handle = ots_world_start_ex(
        game, cache, truck, city, window,
        static_cast<unsigned int>(width), static_cast<unsigned int>(height),
        static_cast<unsigned int>(resScale), static_cast<unsigned int>(preset),
        static_cast<unsigned int>(sectorLimit), static_cast<unsigned int>(aiCount),
        fovDeg, steerSens, buf, sizeof(buf));
    if (window) ANativeWindow_release(window);
    if (game) env->ReleaseStringUTFChars(jgame, game);
    if (cache) env->ReleaseStringUTFChars(jcache, cache);
    if (truck) env->ReleaseStringUTFChars(jtruck, truck);
    if (city) env->ReleaseStringUTFChars(jcity, city);
    if (outMsg && env->GetArrayLength(outMsg) > 0) {
        env->SetObjectArrayElement(outMsg, 0, env->NewStringUTF(buf));
    }
    return static_cast<jlong>(reinterpret_cast<uintptr_t>(handle));
}

extern "C" JNIEXPORT jstring JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeDiscoverTrucks(
    JNIEnv* env, jobject /*thiz*/, jstring jpath) {
    const char* path = jpath ? env->GetStringUTFChars(jpath, nullptr) : nullptr;
    char buf[2048] = {0};
    ots_discover_trucks(path, buf, sizeof(buf));
    if (path) env->ReleaseStringUTFChars(jpath, path);
    return env->NewStringUTF(buf);
}

extern "C" JNIEXPORT jstring JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeExtractUiAssets(
    JNIEnv* env, jobject /*thiz*/, jstring jgame, jstring jout) {
    const char* game = jgame ? env->GetStringUTFChars(jgame, nullptr) : nullptr;
    const char* out = jout ? env->GetStringUTFChars(jout, nullptr) : nullptr;
    char buf[2048] = {0};
    ots_extract_ui_assets(game, out, buf, sizeof(buf));
    if (game) env->ReleaseStringUTFChars(jgame, game);
    if (out) env->ReleaseStringUTFChars(jout, out);
    return env->NewStringUTF(buf);
}

extern "C" JNIEXPORT jbyteArray JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeLoadMenuBgRgba(
    JNIEnv* env, jobject /*thiz*/, jstring jgame) {
    const char* game = jgame ? env->GetStringUTFChars(jgame, nullptr) : nullptr;
    unsigned int w = 0, h = 0;
    size_t len = 0;
    char path_buf[512] = {0};
    unsigned char* rgba = ots_load_menu_bg_rgba(game, &w, &h, &len, path_buf, sizeof(path_buf));
    if (game) env->ReleaseStringUTFChars(jgame, game);
    if (!rgba || w == 0 || h == 0 || len == 0 || len != static_cast<size_t>(w) * static_cast<size_t>(h) * 4u) {
        if (rgba) ots_free_bytes(rgba, len);
        return nullptr;
    }
    const jsize total = static_cast<jsize>(8 + len);
    jbyteArray arr = env->NewByteArray(total);
    if (arr) {
        jbyte hdr[8];
        hdr[0] = static_cast<jbyte>(w & 0xFFu);
        hdr[1] = static_cast<jbyte>((w >> 8) & 0xFFu);
        hdr[2] = static_cast<jbyte>((w >> 16) & 0xFFu);
        hdr[3] = static_cast<jbyte>((w >> 24) & 0xFFu);
        hdr[4] = static_cast<jbyte>(h & 0xFFu);
        hdr[5] = static_cast<jbyte>((h >> 8) & 0xFFu);
        hdr[6] = static_cast<jbyte>((h >> 16) & 0xFFu);
        hdr[7] = static_cast<jbyte>((h >> 24) & 0xFFu);
        env->SetByteArrayRegion(arr, 0, 8, hdr);
        env->SetByteArrayRegion(arr, 8, static_cast<jsize>(len), reinterpret_cast<const jbyte*>(rgba));
    }
    ots_free_bytes(rgba, len);
    return arr;
}

extern "C" JNIEXPORT jbyteArray JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeLoadWorldMapRgba(
    JNIEnv* env, jobject /*thiz*/, jstring jgame) {
    const char* game = jgame ? env->GetStringUTFChars(jgame, nullptr) : nullptr;
    unsigned int width = 0, height = 0;
    float centerX = 0.0f, centerZ = 0.0f, halfSize = 0.0f;
    size_t len = 0;
    unsigned char* rgba = ots_load_world_map_rgba(
        game, &width, &height, &centerX, &centerZ, &halfSize, &len);
    if (game) env->ReleaseStringUTFChars(jgame, game);
    if (!rgba || width == 0 || height == 0 ||
        len != static_cast<size_t>(width) * static_cast<size_t>(height) * 4u ||
        len > static_cast<size_t>(INT32_MAX - 20)) {
        if (rgba) ots_free_bytes(rgba, len);
        return nullptr;
    }
    jbyteArray arr = env->NewByteArray(static_cast<jsize>(20 + len));
    if (arr) {
        auto write_u32 = [&](jsize offset, uint32_t value) {
            jbyte bytes[4] = {
                static_cast<jbyte>(value & 0xFFu),
                static_cast<jbyte>((value >> 8) & 0xFFu),
                static_cast<jbyte>((value >> 16) & 0xFFu),
                static_cast<jbyte>((value >> 24) & 0xFFu),
            };
            env->SetByteArrayRegion(arr, offset, 4, bytes);
        };
        uint32_t centerXBits = 0, centerZBits = 0, halfSizeBits = 0;
        std::memcpy(&centerXBits, &centerX, sizeof(centerXBits));
        std::memcpy(&centerZBits, &centerZ, sizeof(centerZBits));
        std::memcpy(&halfSizeBits, &halfSize, sizeof(halfSizeBits));
        write_u32(0, width);
        write_u32(4, height);
        write_u32(8, centerXBits);
        write_u32(12, centerZBits);
        write_u32(16, halfSizeBits);
        env->SetByteArrayRegion(arr, 20, static_cast<jsize>(len), reinterpret_cast<const jbyte*>(rgba));
    }
    ots_free_bytes(rgba, len);
    return arr;
}

extern "C" JNIEXPORT jstring JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeMissingTexturePaths(
    JNIEnv* env, jobject /*thiz*/) {
    char buf[4096] = {0};
    ots_missing_texture_paths(buf, sizeof(buf));
    return env->NewStringUTF(buf);
}

extern "C" JNIEXPORT jstring JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeExportUiFixture(
    JNIEnv* env, jobject /*thiz*/, jstring jpath, jstring jfallback) {
    const char* path = jpath ? env->GetStringUTFChars(jpath, nullptr) : nullptr;
    const char* fallback = jfallback ? env->GetStringUTFChars(jfallback, nullptr) : nullptr;
    char buf[4096] = {0};
    ots_export_ui_fixture(path, fallback, buf, sizeof(buf));
    if (path) env->ReleaseStringUTFChars(jpath, path);
    if (fallback) env->ReleaseStringUTFChars(jfallback, fallback);
    return env->NewStringUTF(buf);
}

extern "C" JNIEXPORT jstring JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeListCities(
    JNIEnv* env, jobject /*thiz*/, jstring jpath) {
    const char* path = jpath ? env->GetStringUTFChars(jpath, nullptr) : nullptr;
    char buf[16384] = {0};
    ots_list_cities(path, buf, sizeof(buf));
    if (path) env->ReleaseStringUTFChars(jpath, path);
    return env->NewStringUTF(buf);
}

extern "C" JNIEXPORT jstring JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeListJobs(
    JNIEnv* env, jobject /*thiz*/, jstring jpath) {
    const char* path = jpath ? env->GetStringUTFChars(jpath, nullptr) : nullptr;
    char buf[4096] = {0};
    ots_list_jobs(path, buf, sizeof(buf));
    if (path) env->ReleaseStringUTFChars(jpath, path);
    return env->NewStringUTF(buf);
}

extern "C" JNIEXPORT jstring JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeWorldSetJob(
    JNIEnv* env, jobject /*thiz*/, jlong handle, jint jobIdx) {
    char buf[512] = {0};
    void* ptr = reinterpret_cast<void*>(static_cast<uintptr_t>(handle));
    ots_world_set_job(ptr, static_cast<int>(jobIdx), buf, sizeof(buf));
    return env->NewStringUTF(buf);
}

extern "C" JNIEXPORT jstring JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeWorldTeleportCity(
    JNIEnv* env, jobject /*thiz*/, jlong handle, jstring jcity) {
    const char* city = jcity ? env->GetStringUTFChars(jcity, nullptr) : nullptr;
    char buf[512] = {0};
    void* ptr = reinterpret_cast<void*>(static_cast<uintptr_t>(handle));
    ots_world_teleport_city(ptr, city, buf, sizeof(buf));
    if (city) env->ReleaseStringUTFChars(jcity, city);
    return env->NewStringUTF(buf);
}

extern "C" JNIEXPORT void JNICALL
Java_com_example_opentrucksim_OtsNativeBridge_nativeWorldApplySettings(
    JNIEnv* /*env*/, jobject /*thiz*/, jlong handle, jfloat fovDeg, jfloat steerSens,
    jint sectorLimit, jint aiCount) {
    void* ptr = reinterpret_cast<void*>(static_cast<uintptr_t>(handle));
    ots_world_apply_settings(
        ptr, fovDeg, steerSens,
        static_cast<unsigned int>(sectorLimit),
        static_cast<unsigned int>(aiCount));
}
