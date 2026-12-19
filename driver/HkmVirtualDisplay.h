#pragma once

#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif

#define WIN32_NO_STATUS
#include <windows.h>
#undef WIN32_NO_STATUS
#include <ntstatus.h>
#include <bugcodes.h>
#include <wudfwdm.h>
#include <wdf.h>
#include <iddcx.h>

#include <dxgi1_5.h>
#include <d3d11_2.h>
#include <wrl/client.h>

#include <memory>
#include <vector>

namespace HkmVirtualDisplay
{
    constexpr UINT MAX_VIRTUAL_MONITORS = 4;
    constexpr UINT DEFAULT_MONITOR_COUNT = 1;
    constexpr UINT DEFAULT_WIDTH = 1920;
    constexpr UINT DEFAULT_HEIGHT = 1080;
    constexpr UINT DEFAULT_REFRESH = 60;
    constexpr wchar_t REG_CONFIG_PATH[] = L"SOFTWARE\\HKMDisplayConsole\\VirtualDisplay";

    struct DisplayModeSpec
    {
        UINT Width;
        UINT Height;
        UINT Refresh;
    };

    struct DriverConfig
    {
        UINT MonitorCount;
        UINT PreferredWidth;
        UINT PreferredHeight;
        UINT PreferredRefresh;
    };

    /// Creates and holds a D3D11 + DXGI device targeting the OS render adapter.
    class Direct3DDevice
    {
    public:
        explicit Direct3DDevice(LUID adapterLuid);
        HRESULT Init();

        Microsoft::WRL::ComPtr<IDXGIDevice> GetDxgiDevice() const { return m_dxgiDevice; }

    private:
        LUID m_adapterLuid;
        Microsoft::WRL::ComPtr<IDXGIFactory5> m_dxgiFactory;
        Microsoft::WRL::ComPtr<IDXGIAdapter1> m_adapter;
        Microsoft::WRL::ComPtr<ID3D11Device> m_device;
        Microsoft::WRL::ComPtr<ID3D11DeviceContext> m_deviceContext;
        Microsoft::WRL::ComPtr<IDXGIDevice> m_dxgiDevice;
    };

    /// Background thread that drains desktop frames from an IddCx swap chain.
    class SwapChainProcessor
    {
    public:
        SwapChainProcessor(IDDCX_SWAPCHAIN swapChain,
                           std::shared_ptr<Direct3DDevice> device,
                           HANDLE newFrameEvent);
        ~SwapChainProcessor();

        SwapChainProcessor(const SwapChainProcessor&) = delete;
        SwapChainProcessor& operator=(const SwapChainProcessor&) = delete;

    private:
        static DWORD WINAPI ThreadEntry(LPVOID param);
        void Run();

        IDDCX_SWAPCHAIN m_swapChain;
        std::shared_ptr<Direct3DDevice> m_device;
        HANDLE m_newFrameEvent;
        HANDLE m_terminateEvent;
        HANDLE m_thread;
    };

    class MonitorContext
    {
    public:
        MonitorContext(IDDCX_MONITOR monitor, UINT connectorIndex);
        ~MonitorContext();

        void AssignSwapChain(IDDCX_SWAPCHAIN swapChain, LUID renderAdapter, HANDLE newFrameEvent);
        void UnassignSwapChain();

        UINT GetConnectorIndex() const { return m_connectorIndex; }

    private:
        IDDCX_MONITOR m_monitor;
        UINT m_connectorIndex;
        std::unique_ptr<SwapChainProcessor> m_swapChainProcessor;
    };

    class DeviceContext
    {
    public:
        explicit DeviceContext(WDFDEVICE device);

        void InitAdapter();
        void FinishInit(NTSTATUS adapterInitStatus);
        void Cleanup();

        const DriverConfig& GetConfig() const { return m_config; }
        IDDCX_ADAPTER GetAdapter() const { return m_adapter; }

    private:
        void LoadConfigFromRegistry();
        void CreateMonitor(UINT connectorIndex);

        WDFDEVICE m_device;
        IDDCX_ADAPTER m_adapter;
        DriverConfig m_config;
        std::vector<IDDCX_MONITOR> m_monitors;
    };

    /// Generates a valid 128-byte EDID v1.3 descriptor for a virtual display.
    void BuildEdid(UINT width, UINT height, UINT refresh, UINT connectorIndex, BYTE outEdid[128]);

    /// Builds deduplicated mode list starting with the configured preferred mode.
    std::vector<DisplayModeSpec> BuildModeList(const DriverConfig& cfg);
}

struct DeviceContextWrapper
{
    HkmVirtualDisplay::DeviceContext* Context;
};

struct MonitorContextWrapper
{
    HkmVirtualDisplay::MonitorContext* Context;
};

WDF_DECLARE_CONTEXT_TYPE_WITH_NAME(DeviceContextWrapper, GetDeviceContextWrapper);
WDF_DECLARE_CONTEXT_TYPE_WITH_NAME(MonitorContextWrapper, GetMonitorContextWrapper);
