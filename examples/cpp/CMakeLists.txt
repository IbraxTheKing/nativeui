cmake_minimum_required(VERSION 3.16)
project(exemples_nativeui LANGUAGES C CXX)

# cmake -B build -DCMAKE_PREFIX_PATH=<dossier du paquet NativeUI>
find_package(NativeUI CONFIG REQUIRED)
find_package(Threads REQUIRED)

foreach(exemple bonjour taches)
    add_executable(${exemple} ${exemple}.cpp)
    target_link_libraries(${exemple} PRIVATE NativeUI::NativeUI Threads::Threads)
    nativeui_deploy(${exemple})
endforeach()
