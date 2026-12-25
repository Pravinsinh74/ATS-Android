cmake_minimum_required(VERSION 3.22.1)
project(ots_android_jni LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

set(OTS_STATICLIB_REL "${CMAKE_CURRENT_LIST_DIR}/../../../../../target/aarch64-linux-android/release/libots_android.a")
if(DEFINED ENV{OTS_STATICLIB} AND NOT "$ENV{OTS_STATICLIB}" STREQUAL "")
    set(OTS_STATICLIB "$ENV{OTS_STATICLIB}")
elseif(EXISTS "${OTS_STATICLIB_REL}")
    get_filename_component(OTS_STATICLIB "${OTS_STATICLIB_REL}" ABSOLUTE)
else()
    set(OTS_STATICLIB "/home/antigravity/open-truck-sim/target/aarch64-linux-android/release/libots_android.a")
endif()
message(STATUS "Using OTS_STATICLIB=${OTS_STATICLIB}")

add_library(ots_android STATIC IMPORTED)
set_target_properties(ots_android PROPERTIES IMPORTED_LOCATION "${OTS_STATICLIB}")

add_library(ots_android_jni SHARED
    jni_bridge.cpp
)

# Pull in the real Open Truck Sim Rust staticlib and Android system libs only.
target_link_libraries(ots_android_jni
    -Wl,--whole-archive ots_android -Wl,--no-whole-archive
    vulkan
    android
    log
    dl
    m
    c
)
