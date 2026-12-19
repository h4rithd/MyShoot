target_sources(
  myshoot
  PRIVATE controller.h
          daemon.h
          qguiappcurrentscreen.h
          capturerequest.cpp
          controller.cpp
          daemon.cpp
          qguiappcurrentscreen.cpp)

if(NOT WIN32)
  target_sources(myshoot PRIVATE signaldaemon.h signaldaemon.cpp)
endif()
