find_package(Qt${QT_VERSION_MAJOR} CONFIG REQUIRED Core Gui Widgets Svg)

if(UNIX AND NOT APPLE)
  find_package(Qt${QT_VERSION_MAJOR} CONFIG REQUIRED DBus)
endif()

if(USE_WAYLAND_CLIPBOARD)
  find_package(KF6GuiAddons)
endif()

set(CMAKE_AUTOMOC ON)
set(CMAKE_AUTORCC ON)
set(CMAKE_AUTOUIC ON)

if(APPLE)
  set(MYSHOOT_ICNS ${CMAKE_SOURCE_DIR}/packaging/macos/MyShoot.icns)
  set(MACOSX_BUNDLE_ICON_FILE MyShoot.icns)
  set_source_files_properties(${MYSHOOT_ICNS} PROPERTIES MACOSX_PACKAGE_LOCATION "Resources")
  add_executable(myshoot MACOSX_BUNDLE main.cpp ${MYSHOOT_ICNS})
else()
  add_executable(myshoot)
endif()

if(WIN32)
  set_property(TARGET myshoot PROPERTY WIN32_EXECUTABLE true)
endif()

if(WIN32 OR APPLE)
  set_target_properties(myshoot PROPERTIES OUTPUT_NAME "MyShoot")
endif()

add_subdirectory(cli)
add_subdirectory(config)
add_subdirectory(core)
add_subdirectory(utils)
add_subdirectory(widgets)
add_subdirectory(tools)

target_sources(
  myshoot
  PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/../data/myshoot.qrc
          ${CMAKE_CURRENT_SOURCE_DIR}/../data/myshoot.rc # Windows icon and version info
          main.cpp)

target_include_directories(myshoot PUBLIC $<BUILD_INTERFACE:${CMAKE_CURRENT_SOURCE_DIR}/>
                                          $<BUILD_INTERFACE:${CMAKE_BINARY_DIR}/>)

target_link_libraries(
  myshoot
  project_warnings
  project_options
  Qt${QT_VERSION_MAJOR}::Svg
  Qt${QT_VERSION_MAJOR}::Widgets
  KDAB::kdsingleapplication)

target_include_directories(myshoot PRIVATE ${kdsingleapplication_SOURCE_DIR}
                                           ${kdsingleapplication_BINARY_DIR})
target_compile_definitions(myshoot PRIVATE USE_KDSINGLEAPPLICATION=1)

if(UNIX AND NOT APPLE)
  target_link_libraries(myshoot Qt${QT_VERSION_MAJOR}::DBus)
endif()

if(MYSHOOT_USE_QHOTKEY)
  target_compile_definitions(myshoot PRIVATE MYSHOOT_USE_QHOTKEY=1)
  target_link_libraries(myshoot qhotkey)
endif()

if(USE_WAYLAND_CLIPBOARD)
  target_compile_definitions(myshoot PRIVATE USE_WAYLAND_CLIPBOARD=1)
  target_link_libraries(myshoot KF6::GuiAddons)
endif()

if(APPLE)
  set_target_properties(
    myshoot
    PROPERTIES MACOSX_BUNDLE TRUE
               MACOSX_BUNDLE_BUNDLE_NAME "MyShoot"
               MACOSX_BUNDLE_BUNDLE_VERSION ${PROJECT_VERSION}
               MACOSX_BUNDLE_SHORT_VERSION_STRING ${PROJECT_VERSION}
               MACOSX_BUNDLE_GUI_IDENTIFIER "io.github.myshoot.MyShoot"
               MACOSX_BUNDLE_INFO_PLIST ${CMAKE_SOURCE_DIR}/packaging/macos/Info.plist.in)
endif()

if(DEFINED ENV{GIT_HASH})
  set(MYSHOOT_GIT_HASH $ENV{GIT_HASH})
else()
  find_package(Git)
  if(GIT_FOUND)
    execute_process(
      COMMAND ${GIT_EXECUTABLE} rev-parse --short HEAD
      WORKING_DIRECTORY ${CMAKE_SOURCE_DIR}
      OUTPUT_VARIABLE MYSHOOT_GIT_HASH
      ERROR_QUIET)
    string(REGEX REPLACE "\r*\n$" "" MYSHOOT_GIT_HASH "${MYSHOOT_GIT_HASH}")
  endif()
endif()
if(NOT MYSHOOT_GIT_HASH)
  set(MYSHOOT_GIT_HASH "-")
endif()

target_compile_definitions(myshoot PRIVATE MYSHOOT_GIT_HASH="${MYSHOOT_GIT_HASH}")
target_compile_definitions(myshoot PRIVATE APP_PREFIX="${CMAKE_INSTALL_PREFIX}")
target_compile_definitions(myshoot PRIVATE APP_VERSION="v${PROJECT_VERSION}")
if(FLAMESHOT_DEBUG_CAPTURE)
  target_compile_definitions(myshoot PRIVATE FLAMESHOT_DEBUG_CAPTURE)
endif()

# ----------------------------------------------------------------------------
# Installation
include(GNUInstallDirs)

install(
  TARGETS myshoot
  BUNDLE DESTINATION .
  RUNTIME DESTINATION ${CMAKE_INSTALL_BINDIR})

if(UNIX AND NOT APPLE)
  install(FILES ${CMAKE_SOURCE_DIR}/data/linux/io.github.myshoot.MyShoot.desktop
          DESTINATION ${CMAKE_INSTALL_DATAROOTDIR}/applications)
  configure_file(${CMAKE_SOURCE_DIR}/data/linux/io.github.myshoot.MyShoot.service.in
                 ${CMAKE_CURRENT_BINARY_DIR}/io.github.myshoot.MyShoot.service)
  install(FILES ${CMAKE_CURRENT_BINARY_DIR}/io.github.myshoot.MyShoot.service
          DESTINATION ${CMAKE_INSTALL_DATAROOTDIR}/dbus-1/services)
  install(FILES ${CMAKE_SOURCE_DIR}/data/img/brand/myshoot-256.png
          DESTINATION ${CMAKE_INSTALL_DATAROOTDIR}/icons/hicolor/256x256/apps
          RENAME io.github.myshoot.MyShoot.png)
  install(FILES ${CMAKE_SOURCE_DIR}/data/img/brand/myshoot.svg
          DESTINATION ${CMAKE_INSTALL_DATAROOTDIR}/icons/hicolor/scalable/apps
          RENAME io.github.myshoot.MyShoot.svg)
endif()

# windeployqt: gather Qt runtime next to MyShoot.exe
get_target_property(MYSHOOT_QT_CORE_TYPE Qt6::Core TYPE)
if(WIN32 AND MYSHOOT_QT_CORE_TYPE STREQUAL "SHARED_LIBRARY")
  foreach(prefix ${CMAKE_PREFIX_PATH})
    list(APPEND WINDEPLOYQT_SEARCH_PATHS "${prefix}/bin")
  endforeach()
  list(APPEND WINDEPLOYQT_SEARCH_PATHS "$ENV{QTDIR}/bin")
  find_program(WINDEPLOYQT_EXE windeployqt.exe windeployqt6.exe PATHS ${WINDEPLOYQT_SEARCH_PATHS})
  if(WINDEPLOYQT_EXE)
    add_custom_command(
      TARGET myshoot
      POST_BUILD
      COMMAND ${CMAKE_COMMAND} -E remove_directory ${CMAKE_BINARY_DIR}/windeployqt_stuff
      COMMAND ${WINDEPLOYQT_EXE} --release --no-translations --compiler-runtime --no-system-d3d-compiler
              --no-opengl-sw --no-quick-import
              --skip-plugin-types tls,networkinformation,qmltooling,generic --dir ${CMAKE_BINARY_DIR}/windeployqt_stuff $<TARGET_FILE:myshoot>)
    install(DIRECTORY ${CMAKE_BINARY_DIR}/windeployqt_stuff/ DESTINATION bin)
  else()
    message(WARNING "windeployqt not found")
  endif()
endif()

# macOS: bundle Qt into the .app and build a DMG
if(APPLE)
  find_program(MACDEPLOYQT_EXECUTABLE macdeployqt HINTS ${Qt6_DIR}/../../../bin)
  if(MACDEPLOYQT_EXECUTABLE)
    add_custom_target(
      deploy_app
      COMMAND ${MACDEPLOYQT_EXECUTABLE} "$<TARGET_BUNDLE_DIR:myshoot>"
      COMMAND ${CMAKE_SOURCE_DIR}/packaging/macos/prune_bundle.sh "$<TARGET_BUNDLE_DIR:myshoot>"
      COMMAND codesign --force --deep --sign - "$<TARGET_BUNDLE_DIR:myshoot>"
      DEPENDS myshoot
      COMMENT "Bundling Qt into MyShoot.app")
  endif()
  add_custom_target(
    create_dmg
    COMMAND ${CMAKE_SOURCE_DIR}/packaging/macos/create_dmg.sh "$<TARGET_BUNDLE_DIR:myshoot>"
            "${CMAKE_BINARY_DIR}/MyShoot-${PROJECT_VERSION}-macos.dmg" "" ""
    DEPENDS deploy_app
    WORKING_DIRECTORY ${CMAKE_CURRENT_BINARY_DIR}
    COMMENT "Creating DMG"
    VERBATIM)
endif()
