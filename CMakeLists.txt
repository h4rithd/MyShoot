cmake_minimum_required(VERSION 3.22)

# MyShoot: a minimal, offline, clipboard-only screenshot tool.
# Inspired by and derived from Flameshot (https://github.com/flameshot-org/flameshot).

set(MYSHOOT_VERSION 3.0.0)

# Must be set before project(): afterwards the empty cache entry created by
# project() wins and the binary is stamped with the build machine's macOS
# version (the 1.0.0 release only ran on macOS 26). Qt 6.10 needs macOS 13.
if(APPLE)
  set(CMAKE_OSX_DEPLOYMENT_TARGET "13.0" CACHE STRING "Minimum macOS version")
endif()

project(
  myshoot
  VERSION ${MYSHOOT_VERSION}
  LANGUAGES CXX)
set(PROJECT_NAME_CAPITALIZED "MyShoot")

include(FetchContent)
# QT_DEFAULT_MAJOR_VERSION is used by QHotkey
set(QT_DEFAULT_MAJOR_VERSION 6 CACHE STRING "")
set(QT_VERSION_MAJOR 6 CACHE STRING "")
option(BUILD_SHARED_LIBS "Build shared libraries" OFF)
if(WIN32)
  set(QHOTKEY_INSTALL OFF CACHE BOOL "qHotkey install")
endif()

set(CMAKE_POSITION_INDEPENDENT_CODE ON)

if(MSVC)
  # Link the C/C++ runtime statically so MyShoot.exe runs on a clean Windows
  # install without the Visual C++ redistributable (needs Qt built with
  # -static-runtime when Qt itself is static).
  option(MYSHOOT_STATIC_MSVC_RUNTIME "Link the MSVC runtime statically" OFF)
  if(MYSHOOT_STATIC_MSVC_RUNTIME)
    set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreaded$<$<CONFIG:Debug>:Debug>")
  endif()
  add_compile_options(/guard:cf /utf-8)
  add_link_options(/GUARD:CF)
endif()

if(WIN32)
  add_definitions(-DMYSHOOT_VERSION_MAJOR=${PROJECT_VERSION_MAJOR})
  add_definitions(-DMYSHOOT_VERSION_MINOR=${PROJECT_VERSION_MINOR})
  add_definitions(-DMYSHOOT_VERSION_BUGFIX=${PROJECT_VERSION_PATCH})
  add_definitions(-DMYSHOOT_VERSION_BUILD=1)
  add_definitions(-DMYSHOOT_VERSION_STRING="${PROJECT_VERSION}")
endif()

option(USE_PORTABLE_CONFIG "Store config next to the executable" OFF)
# Single-instance ID. Change it only for test builds that must run next to
# an installed copy.
set(MYSHOOT_APP_ID "io.github.myshoot.MyShoot" CACHE STRING "Single-instance ID")
add_compile_definitions(MYSHOOT_APP_ID="${MYSHOOT_APP_ID}")
if(USE_PORTABLE_CONFIG)
  add_compile_definitions(USE_PORTABLE_CONFIG)
endif()

option(USE_WAYLAND_CLIPBOARD "Use KF GuiAddons Wayland clipboard" OFF)
option(MYSHOOT_X11_HOTKEY "Register the global hotkey on Linux/X11" ON)

include(cmake/StandardProjectSettings.cmake)

add_library(project_options INTERFACE)
target_compile_features(project_options INTERFACE cxx_std_20)
add_library(project_warnings INTERFACE)

include(cmake/Cache.cmake)
include(cmake/CompilerWarnings.cmake)
include(cmake/Sanitizers.cmake)
enable_sanitizers(project_options)

# Single instance handling (so a second launch talks to the running daemon)
set(KDSingleApplication_EXAMPLES OFF CACHE BOOL "")
set(KDSingleApplication_STATIC ON CACHE BOOL "")
FetchContent_Declare(
  kdsingleApplication
  GIT_REPOSITORY https://github.com/KDAB/KDSingleApplication.git
  GIT_TAG b63420aebb78df20e37310bb090f075990a5a4f6 # v1.2.1
)
FetchContent_MakeAvailable(kdsingleApplication)

include(cmake/StaticAnalyzers.cmake)

# Global hotkey (Cmd+Shift+X on macOS, Ctrl+Shift+X elsewhere)
set(MYSHOOT_USE_QHOTKEY OFF)
if(WIN32 OR APPLE)
  set(MYSHOOT_USE_QHOTKEY ON)
elseif(UNIX AND MYSHOOT_X11_HOTKEY)
  set(MYSHOOT_USE_QHOTKEY ON)
endif()

if(MYSHOOT_USE_QHOTKEY)
  FetchContent_Declare(
    qHotKey
    GIT_REPOSITORY https://github.com/flameshot-org/QHotkey
    GIT_TAG d7063877c14d5ae2b489dc70bbe02e76a43bf38b)
  FetchContent_MakeAvailable(QHotKey)
endif()

add_subdirectory(src)

# CPack
set(CPACK_PACKAGE_NAME "MyShoot")
set(CPACK_PACKAGE_VENDOR "MyShoot")
set(CPACK_PACKAGE_DESCRIPTION_SUMMARY "Minimal offline screenshot tool, inspired by Flameshot.")
set(CPACK_PACKAGE_VERSION ${PROJECT_VERSION})
set(CPACK_RESOURCE_FILE_LICENSE "${CMAKE_SOURCE_DIR}/LICENSE")

if(WIN32)
  # Windows ships as a single portable MyShoot.exe (see the CI workflow);
  # there is no installer.
  set(CPACK_GENERATOR ZIP)
  set(CPACK_PACKAGE_FILE_NAME "MyShoot-${PROJECT_VERSION}-windows-x64")
elseif(APPLE)
  set(CPACK_GENERATOR ZIP)
  set(CPACK_PACKAGE_FILE_NAME "MyShoot-${PROJECT_VERSION}-macos")
else()
  set(CPACK_GENERATOR TGZ)
  set(CPACK_PACKAGE_FILE_NAME "MyShoot-${PROJECT_VERSION}-linux")
endif()

include(CPack)
