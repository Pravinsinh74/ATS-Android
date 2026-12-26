cmake_minimum_required(VERSION 3.22.1)
project(ots_android_jni LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

set(OTS_STATICLIB "" CACHE FILEPATH "Path to libots_android.a")
if(NOT OTS_STATICLIB AND DEFINED ENV{OTS_STATICLIB})
    set(OTS_STATICLIB "$ENV{OTS_STATICLIB}")
endif()
if(NOT OTS_STATICLIB AND DEFINED ENV{CARGO_TARGET_DIR})
    set(_CARGO_CAND "$ENV{CARGO_TARGET_DIR}/aarch64-linux-android/release/libots_android.a")
    if(EXISTS "${_CARGO_CAND}")
        set(OTS_STATICLIB "${_CARGO_CAND}")
    endif()
endif()
if(NOT OTS_STATICLIB)
    set(_MONO_CAND "${CMAKE_CURRENT_LIST_DIR}/../../../../../target/aarch64-linux-android/release/libots_android.a")
    set(_SIB_CAND "${CMAKE_CURRENT_LIST_DIR}/../../../../../../open-truck-sim/target/aarch64-linux-android/release/libots_android.a")
    if(EXISTS "${_MONO_CAND}")
        set(OTS_STATICLIB "${_MONO_CAND}")
    elseif(EXISTS "${_SIB_CAND}")
        set(OTS_STATICLIB "${_SIB_CAND}")
    else()
        set(OTS_STATICLIB "${_MONO_CAND}")
    endif()
endif()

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
