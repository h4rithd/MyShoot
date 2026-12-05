target_sources(
  myshoot
  PRIVATE flameshot.h
          flameshotdaemon.h
          qguiappcurrentscreen.h
          capturerequest.cpp
          flameshot.cpp
          flameshotdaemon.cpp
          qguiappcurrentscreen.cpp)

if(UNIX AND NOT APPLE)
  target_sources(myshoot PRIVATE flameshotdbusadapter.h flameshotdbusadapter.cpp)
endif()

if(NOT WIN32)
  target_sources(myshoot PRIVATE signaldaemon.h signaldaemon.cpp)
endif()
