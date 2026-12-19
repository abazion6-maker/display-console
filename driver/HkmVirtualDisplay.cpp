#include "HkmVirtualDisplay.h"

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <cstring>

namespace
{
    constexpr UINT MIN_WIDTH = 640;
    constexpr UINT MAX_WIDTH = 3840;
    constexpr UINT MIN_HEIGHT = 480;
    constexpr UINT MAX_HEIGHT = 2160;
    constexpr UINT MIN_REFRESH = 30;
    constexpr UINT MAX_REFRESH = 144;

    UINT ClampUint(UINT value, UINT minVal, UINT maxVal)
    {
        return std::max(minVal, std::min(value, maxVal));
    }

    UINT ReadRegistryDword(HKEY root, const wchar_t* subKey, const wchar_t* valueName, UINT defaultValue)
    {
        HKEY hKey = nullptr;
        if (RegOpenKeyExW(root, subKey, 0, KEY_READ, &hKey) != ERROR_SUCCESS)
        {
            return defaultValue;
        }
        DWORD data = 0;
        DWORD dataSize = sizeof(data);
        DWORD type = 0;
        LSTATUS status = RegQueryValueExW(hKey, valueName, nullptr, &type, reinterpret_cast<LPBYTE>(&data), &dataSize);
        RegCloseKey(hKey);
        if (status == ERROR_SUCCESS && type == REG_DWORD)
        {
            return static_cast<UINT>(data);
        }
        return defaultValue;
    }

    void FillVideoSignalInfo(DISPLAYCONFIG_VIDEO_SIGNAL_INFO& info, UINT width, UINT height, UINT refresh, UINT vSyncDivider)
    {
        RtlZeroMemory(&info, sizeof(info));
        const UINT totalWidth = width + 160;
        const UINT totalHeight = height + 45;
        info.pixelRate = static_cast<UINT64>(totalWidth) * static_cast<UINT64>(totalHeight) * static_cast<UINT64>(refresh);
        info.hSyncFreq.Numerator = refresh * totalHeight;
        info.hSyncFreq.Denominator = 1;
        info.vSyncFreq.Numerator = refresh;
        info.vSyncFreq.Denominator = 1;
        info.activeSize.cx = width;
        info.activeSize.cy = height;
        info.totalSize.cx = totalWidth;
        info.totalSize.cy = totalHeight;
        info.AdditionalSignalInfo.vSyncFreqDivider = vSyncDivider;
        info.AdditionalSignalInfo.videoStandard = 255;
        info.scanLineOrdering = DISPLAYCONFIG_SCANLINE_ORDERING_PROGRESSIVE;
    }

    IDDCX_MONITOR_MODE CreateMonitorMode(UINT width, UINT height, UINT refresh, IDDCX_MONITOR_MODE_ORIGIN origin)
    {
        IDDCX_MONITOR_MODE mode{};
        mode.Size = sizeof(mode);
        mode.Origin = origin;
        // Monitor mode vSyncFreqDivider must be 0 per IddCx specification.
        FillVideoSignalInfo(mode.MonitorVideoSignalInfo, width, height, refresh, 0);
        return mode;
    }

    IDDCX_TARGET_MODE CreateTargetMode(UINT width, UINT height, UINT refresh)
    {
        IDDCX_TARGET_MODE mode{};
        mode.Size = sizeof(mode);
        // Target mode vSyncFreqDivider must be >= 1 per IddCx specification.
        FillVideoSignalInfo(mode.TargetVideoSignalInfo.targetVideoSignalInfo, width, height, refresh, 1);
        mode.RequiredBandwidth = static_cast<UINT64>(width) * static_cast<UINT64>(height) * static_cast<UINT64>(refresh);
        return mode;
    }

    // Deterministic unique container GUID per virtual connector.
    GUID BuildContainerGuid(UINT connectorIndex)
    {
        // {7A4B1C9E-2D8F-4E3A-9B10-00484B4D00xx} ("HKM")
        GUID guid = {
            0x7a4b1c9e, 0x2d8f, 0x4e3a,
            { 0x9b, 0x10, 0x00, 0x48, 0x4b, 0x4d, 0x00, static_cast<unsigned char>(connectorIndex + 1) }
        };
        return guid;
    }
}

namespace HkmVirtualDisplay
{
    void BuildEdid(UINT width, UINT height, UINT refresh, UINT connectorIndex, BYTE outEdid[128])
    {
        RtlZeroMemory(outEdid, 128);

        // Standard EDID header (bytes 0..7)
        const BYTE header[8] = { 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00 };
        memcpy(outEdid, header, sizeof(header));

        // PNP manufacturer ID "HKM" encoded in 5-bit big-endian fields.
        // H=8, K=11, M=13 -> (8<<10)|(11<<5)|13 = 0x216D
        outEdid[8] = 0x21;
        outEdid[9] = 0x6D;

        // Product code (little-endian) + serial number
        const UINT product = 0x0100 + connectorIndex;
        outEdid[10] = static_cast<BYTE>(product & 0xFF);
        outEdid[11] = static_cast<BYTE>((product >> 8) & 0xFF);
        outEdid[12] = static_cast<BYTE>(connectorIndex + 1);
        outEdid[13] = 0x00;
        outEdid[14] = 0x4D;
        outEdid[15] = 0x4B;

        // Manufacture week/year (2026)
        outEdid[16] = 1;
        outEdid[17] = 36; // 1990 + 36 = 2026

        // EDID version 1.3
        outEdid[18] = 1;
        outEdid[19] = 3;

        // Digital input, 8-bit compatible display, approximate physical size (53cm x 30cm)
        outEdid[20] = 0x80;
        outEdid[21] = 53;
        outEdid[22] = 30;
        outEdid[23] = 120; // gamma 2.2
        outEdid[24] = 0x0A; // RGB color, preferred timing mode in DTD #1

        // Standard sRGB chromaticity coordinates
        const BYTE chroma[10] = { 0xEE, 0x91, 0xA3, 0x54, 0x4C, 0x99, 0x26, 0x0F, 0x50, 0x54 };
        memcpy(&outEdid[25], chroma, sizeof(chroma));

        // Established timings (common safe modes)
        outEdid[35] = 0x21;
        outEdid[36] = 0x08;
        outEdid[37] = 0x00;

        // Unused standard timings marked 0x01, 0x01
        for (int i = 38; i < 54; i += 2)
        {
            outEdid[i] = 0x01;
            outEdid[i + 1] = 0x01;
        }

        // Descriptor 1 (bytes 54..71): Detailed timing for preferred mode
        const UINT hBlank = 160;
        const UINT vBlank = 45;
        const UINT totalH = width + hBlank;
        const UINT totalV = height + vBlank;
        UINT pixelClock10kHz = (totalH * totalV * refresh) / 10000;
        if (pixelClock10kHz > 0xFFFF)
        {
            pixelClock10kHz = 0xFFFF;
        }
        outEdid[54] = static_cast<BYTE>(pixelClock10kHz & 0xFF);
        outEdid[55] = static_cast<BYTE>((pixelClock10kHz >> 8) & 0xFF);
        outEdid[56] = static_cast<BYTE>(width & 0xFF);
        outEdid[57] = static_cast<BYTE>(hBlank & 0xFF);
        outEdid[58] = static_cast<BYTE>((((width >> 8) & 0x0F) << 4) | ((hBlank >> 8) & 0x0F));
        outEdid[59] = static_cast<BYTE>(height & 0xFF);
        outEdid[60] = static_cast<BYTE>(vBlank & 0xFF);
        outEdid[61] = static_cast<BYTE>((((height >> 8) & 0x0F) << 4) | ((vBlank >> 8) & 0x0F));
        outEdid[62] = 48; // H front porch
        outEdid[63] = 32; // H sync width
        outEdid[64] = (3 << 4) | 5; // V front porch / sync width
        outEdid[65] = 0x00;
        outEdid[66] = 0x12; // 530mm & 300mm lower bits
        outEdid[67] = 0x2C;
        outEdid[68] = 0x21;
        outEdid[69] = 0x00;
        outEdid[70] = 0x00;
        outEdid[71] = 0x1E; // digital separate sync

        // Descriptor 2 (bytes 72..89): Range limits (24..144 Hz, 30..160 kHz)
        outEdid[75] = 0xFD;
        outEdid[77] = 24;
        outEdid[78] = 144;
        outEdid[79] = 30;
        outEdid[80] = 160;
        outEdid[81] = 60; // max pixel clock 600 MHz
        outEdid[83] = 0x0A;
        memset(&outEdid[84], 0x20, 6);

        // Descriptor 3 (bytes 90..107): Monitor name "HKM Virtual N"
        outEdid[93] = 0xFC;
        char nameBuf[14];
        sprintf_s(nameBuf, "HKM Display %u", connectorIndex + 1);
        const size_t nameLen = strlen(nameBuf);
        for (size_t i = 0; i < 13; ++i)
        {
            if (i < nameLen)
            {
                outEdid[95 + i] = static_cast<BYTE>(nameBuf[i]);
            }
            else if (i == nameLen)
            {
                outEdid[95 + i] = 0x0A;
            }
            else
            {
                outEdid[95 + i] = 0x20;
            }
        }

        // Descriptor 4 (bytes 108..125): Serial string
        outEdid[111] = 0xFF;
        char serialBuf[14];
        sprintf_s(serialBuf, "HKM-VD-%02u", connectorIndex + 1);
        const size_t serialLen = strlen(serialBuf);
        for (size_t i = 0; i < 13; ++i)
        {
            if (i < serialLen)
            {
                outEdid[113 + i] = static_cast<BYTE>(serialBuf[i]);
            }
            else if (i == serialLen)
            {
                outEdid[113 + i] = 0x0A;
            }
            else
            {
                outEdid[113 + i] = 0x20;
            }
        }

        // Checksum byte (127) makes sum of all 128 bytes divisible by 256.
        UINT sum = 0;
        for (int i = 0; i < 127; ++i)
        {
            sum += outEdid[i];
        }
        outEdid[127] = static_cast<BYTE>((256 - (sum & 0xFF)) & 0xFF);
    }

    std::vector<DisplayModeSpec> BuildModeList(const DriverConfig& cfg)
    {
        std::vector<DisplayModeSpec> modes;
        auto pushUnique = [&modes](UINT w, UINT h, UINT hz) {
            for (const auto& m : modes)
            {
                if (m.Width == w && m.Height == h && m.Refresh == hz)
                {
                    return;
                }
            }
            modes.push_back({ w, h, hz });
        };

        pushUnique(cfg.PreferredWidth, cfg.PreferredHeight, cfg.PreferredRefresh);
        pushUnique(1920, 1080, 60);
        pushUnique(1600, 900, 60);
        pushUnique(1280, 720, 60);
        pushUnique(1024, 768, 60);
        return modes;
    }

    Direct3DDevice::Direct3DDevice(LUID adapterLuid)
        : m_adapterLuid(adapterLuid)
    {
    }

    HRESULT Direct3DDevice::Init()
    {
        HRESULT hr = CreateDXGIFactory2(0, IID_PPV_ARGS(&m_dxgiFactory));
        if (FAILED(hr))
        {
            return hr;
        }

        hr = m_dxgiFactory->EnumAdapterByLuid(m_adapterLuid, IID_PPV_ARGS(&m_adapter));
        if (FAILED(hr))
        {
            // Fall back to default DXGI adapter if the requested LUID is unavailable.
            hr = m_dxgiFactory->EnumAdapters1(0, &m_adapter);
            if (FAILED(hr))
            {
                return hr;
            }
        }

        hr = D3D11CreateDevice(
            m_adapter.Get(),
            D3D_DRIVER_TYPE_UNKNOWN,
            nullptr,
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            nullptr,
            0,
            D3D11_SDK_VERSION,
            &m_device,
            nullptr,
            &m_deviceContext);
        if (FAILED(hr))
        {
            return hr;
        }

        return m_device.As(&m_dxgiDevice);
    }

    SwapChainProcessor::SwapChainProcessor(IDDCX_SWAPCHAIN swapChain,
                                           std::shared_ptr<Direct3DDevice> device,
                                           HANDLE newFrameEvent)
        : m_swapChain(swapChain),
          m_device(std::move(device)),
          m_newFrameEvent(newFrameEvent),
          m_terminateEvent(CreateEventW(nullptr, TRUE, FALSE, nullptr)),
          m_thread(nullptr)
    {
        m_thread = CreateThread(nullptr, 0, &SwapChainProcessor::ThreadEntry, this, 0, nullptr);
    }

    SwapChainProcessor::~SwapChainProcessor()
    {
        if (m_terminateEvent != nullptr)
        {
            SetEvent(m_terminateEvent);
        }
        if (m_thread != nullptr)
        {
            WaitForSingleObject(m_thread, 5000);
            CloseHandle(m_thread);
            m_thread = nullptr;
        }
        if (m_terminateEvent != nullptr)
        {
            CloseHandle(m_terminateEvent);
            m_terminateEvent = nullptr;
        }
        WdfObjectDelete(m_swapChain);
    }

    DWORD WINAPI SwapChainProcessor::ThreadEntry(LPVOID param)
    {
        auto* self = static_cast<SwapChainProcessor*>(param);
        self->Run();
        return 0;
    }

    void SwapChainProcessor::Run()
    {
        DWORD avTask = 0;
        if (!m_device || !m_device->GetDxgiDevice())
        {
            return;
        }

        IDARG_IN_SWAPCHAINSETDEVICE setDevice{};
        setDevice.pDevice = m_device->GetDxgiDevice().Get();
        HRESULT hr = IddCxSwapChainSetDevice(m_swapChain, &setDevice);
        if (FAILED(hr))
        {
            return;
        }

        HANDLE waitHandles[2] = { m_newFrameEvent, m_terminateEvent };
        (void)avTask;

        for (;;)
        {
            IDARG_OUT_RELEASEANDACQUIREBUFFER buffer{};
            hr = IddCxSwapChainReleaseAndAcquireBuffer(m_swapChain, &buffer);
            if (hr == E_PENDING)
            {
                const DWORD waited = WaitForMultipleObjects(2, waitHandles, FALSE, 1000);
                if (waited == WAIT_OBJECT_0 + 1)
                {
                    break;
                }
                continue;
            }
            if (FAILED(hr))
            {
                break;
            }

            // Release the acquired surface reference promptly after signaling completion.
            Microsoft::WRL::ComPtr<IDXGIResource> surface;
            surface.Attach(buffer.MetaData.pSurface);
            surface.Reset();

            hr = IddCxSwapChainFinishedProcessingFrame(m_swapChain);
            if (FAILED(hr))
            {
                break;
            }
        }
    }

    MonitorContext::MonitorContext(IDDCX_MONITOR monitor, UINT connectorIndex)
        : m_monitor(monitor),
          m_connectorIndex(connectorIndex)
    {
    }

    MonitorContext::~MonitorContext()
    {
        UnassignSwapChain();
    }

    void MonitorContext::AssignSwapChain(IDDCX_SWAPCHAIN swapChain, LUID renderAdapter, HANDLE newFrameEvent)
    {
        m_swapChainProcessor.reset();
        auto d3d = std::make_shared<Direct3DDevice>(renderAdapter);
        if (FAILED(d3d->Init()))
        {
            WdfObjectDelete(swapChain);
            return;
        }
        m_swapChainProcessor = std::make_unique<SwapChainProcessor>(swapChain, std::move(d3d), newFrameEvent);
    }

    void MonitorContext::UnassignSwapChain()
    {
        m_swapChainProcessor.reset();
    }

    DeviceContext::DeviceContext(WDFDEVICE device)
        : m_device(device),
          m_adapter(nullptr),
          m_config{ DEFAULT_MONITOR_COUNT, DEFAULT_WIDTH, DEFAULT_HEIGHT, DEFAULT_REFRESH }
    {
    }

    void DeviceContext::LoadConfigFromRegistry()
    {
        m_config.MonitorCount = ClampUint(
            ReadRegistryDword(HKEY_LOCAL_MACHINE, REG_CONFIG_PATH, L"MonitorCount", DEFAULT_MONITOR_COUNT),
            1,
            MAX_VIRTUAL_MONITORS);
        m_config.PreferredWidth = ClampUint(
            ReadRegistryDword(HKEY_LOCAL_MACHINE, REG_CONFIG_PATH, L"PreferredWidth", DEFAULT_WIDTH),
            MIN_WIDTH,
            MAX_WIDTH);
        m_config.PreferredHeight = ClampUint(
            ReadRegistryDword(HKEY_LOCAL_MACHINE, REG_CONFIG_PATH, L"PreferredHeight", DEFAULT_HEIGHT),
            MIN_HEIGHT,
            MAX_HEIGHT);
        m_config.PreferredRefresh = ClampUint(
            ReadRegistryDword(HKEY_LOCAL_MACHINE, REG_CONFIG_PATH, L"PreferredRefresh", DEFAULT_REFRESH),
            MIN_REFRESH,
            MAX_REFRESH);
    }

    void DeviceContext::InitAdapter()
    {
        if (m_adapter != nullptr)
        {
            return;
        }
        LoadConfigFromRegistry();

        IDDCX_ADAPTER_CAPS caps{};
        caps.Size = sizeof(caps);
        caps.Flags = IDDCX_ADAPTER_FLAGS_NONE;
        caps.MaxDisplayPipelineRate = static_cast<UINT64>(MAX_WIDTH) * MAX_HEIGHT * MAX_REFRESH * MAX_VIRTUAL_MONITORS;
        caps.MaxMonitorsSupported = MAX_VIRTUAL_MONITORS;
        caps.EndPointDiagnostics.Size = sizeof(caps.EndPointDiagnostics);
        caps.EndPointDiagnostics.TransmissionType = IDDCX_TRANSMISSION_TYPE_NETWORK_OTHER;
        caps.EndPointDiagnostics.pEndPointFriendlyName = L"HKM Virtual Display";
        caps.EndPointDiagnostics.pEndPointManufacturerName = L"HKM DISPLAY CONSOLE";
        caps.EndPointDiagnostics.pEndPointModelName = L"HKM Virtual Display Adapter";
        caps.EndPointDiagnostics.GammaSupport = IDDCX_FEATURE_IMPLEMENTATION_NONE;

        WDF_OBJECT_ATTRIBUTES attrs;
        WDF_OBJECT_ATTRIBUTES_INIT_CONTEXT_TYPE(&attrs, DeviceContextWrapper);

        IDARG_IN_ADAPTER_INIT initIn{};
        initIn.WdfDevice = m_device;
        initIn.pCaps = &caps;
        initIn.ObjectAttributes = &attrs;

        IDARG_OUT_ADAPTER_INIT initOut{};
        NTSTATUS status = IddCxAdapterInitAsync(&initIn, &initOut);
        if (NT_SUCCESS(status))
        {
            m_adapter = initOut.AdapterObject;
            auto* wrapper = GetDeviceContextWrapper(m_adapter);
            wrapper->Context = this;
        }
    }

    void DeviceContext::FinishInit(NTSTATUS adapterInitStatus)
    {
        if (!NT_SUCCESS(adapterInitStatus) || m_adapter == nullptr)
        {
            return;
        }
        for (UINT i = 0; i < m_config.MonitorCount; ++i)
        {
            CreateMonitor(i);
        }
    }

    void DeviceContext::CreateMonitor(UINT connectorIndex)
    {
        BYTE edid[128];
        BuildEdid(m_config.PreferredWidth, m_config.PreferredHeight, m_config.PreferredRefresh, connectorIndex, edid);

        IDDCX_MONITOR_INFO info{};
        info.Size = sizeof(info);
        info.MonitorType = DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EXTERNAL;
        info.ConnectorIndex = connectorIndex;
        info.MonitorDescription.Size = sizeof(info.MonitorDescription);
        info.MonitorDescription.Type = IDDCX_MONITOR_DESCRIPTION_TYPE_EDID;
        info.MonitorDescription.DataSize = sizeof(edid);
        info.MonitorDescription.pData = edid;
        info.MonitorContainerId = BuildContainerGuid(connectorIndex);

        WDF_OBJECT_ATTRIBUTES attrs;
        WDF_OBJECT_ATTRIBUTES_INIT_CONTEXT_TYPE(&attrs, MonitorContextWrapper);

        IDARG_IN_MONITORCREATE createIn{};
        createIn.ObjectAttributes = &attrs;
        createIn.pMonitorInfo = &info;

        IDARG_OUT_MONITORCREATE createOut{};
        NTSTATUS status = IddCxMonitorCreate(m_adapter, &createIn, &createOut);
        if (!NT_SUCCESS(status))
        {
            return;
        }

        auto* monCtx = new MonitorContext(createOut.MonitorObject, connectorIndex);
        auto* monWrapper = GetMonitorContextWrapper(createOut.MonitorObject);
        monWrapper->Context = monCtx;

        IDARG_OUT_MONITORARRIVAL arrivalOut{};
        status = IddCxMonitorArrival(createOut.MonitorObject, &arrivalOut);
        if (NT_SUCCESS(status))
        {
            m_monitors.push_back(createOut.MonitorObject);
        }
        else
        {
            delete monCtx;
            monWrapper->Context = nullptr;
            WdfObjectDelete(createOut.MonitorObject);
        }
    }

    void DeviceContext::Cleanup()
    {
        for (IDDCX_MONITOR mon : m_monitors)
        {
            auto* wrapper = GetMonitorContextWrapper(mon);
            if (wrapper && wrapper->Context)
            {
                wrapper->Context->UnassignSwapChain();
                delete wrapper->Context;
                wrapper->Context = nullptr;
            }
            (void)IddCxMonitorDeparture(mon);
        }
        m_monitors.clear();
    }
}

// ---------------------------------------------------------------------------
// WDF & IddCx C callbacks
// ---------------------------------------------------------------------------

static VOID HkmDeviceContextCleanup(_In_ WDFOBJECT Object)
{
    auto* wrapper = GetDeviceContextWrapper(Object);
    if (wrapper && wrapper->Context)
    {
        wrapper->Context->Cleanup();
        delete wrapper->Context;
        wrapper->Context = nullptr;
    }
}

static NTSTATUS HkmDeviceD0Entry(
    _In_ WDFDEVICE Device,
    _In_ WDF_POWER_DEVICE_STATE PreviousState)
{
    auto* wrapper = GetDeviceContextWrapper(Device);
    if (wrapper && wrapper->Context && PreviousState == WdfPowerDeviceD3Final)
    {
        wrapper->Context->InitAdapter();
    }
    return STATUS_SUCCESS;
}

static NTSTATUS HkmIddCxAdapterInitFinished(
    _In_ IDDCX_ADAPTER AdapterObject,
    _In_ const IDARG_IN_ADAPTER_INIT_FINISHED* pInArgs)
{
    auto* wrapper = GetDeviceContextWrapper(AdapterObject);
    if (wrapper && wrapper->Context)
    {
        wrapper->Context->FinishInit(pInArgs->AdapterInitStatus);
    }
    return STATUS_SUCCESS;
}

static NTSTATUS HkmIddCxAdapterCommitModes(
    _In_ IDDCX_ADAPTER AdapterObject,
    _In_ const IDARG_IN_COMMITMODES* pInArgs)
{
    UNREFERENCED_PARAMETER(AdapterObject);
    UNREFERENCED_PARAMETER(pInArgs);
    return STATUS_SUCCESS;
}

static NTSTATUS HkmIddCxParseMonitorDescription(
    _In_ const IDARG_IN_PARSEMONITORDESCRIPTION* pInArgs,
    _Out_ IDARG_OUT_PARSEMONITORDESCRIPTION* pOutArgs)
{
    HkmVirtualDisplay::DriverConfig cfg{
        HkmVirtualDisplay::DEFAULT_MONITOR_COUNT,
        HkmVirtualDisplay::DEFAULT_WIDTH,
        HkmVirtualDisplay::DEFAULT_HEIGHT,
        HkmVirtualDisplay::DEFAULT_REFRESH
    };
    const auto modes = HkmVirtualDisplay::BuildModeList(cfg);
    pOutArgs->MonitorModeBufferOutputCount = static_cast<UINT>(modes.size());
    pOutArgs->PreferredMonitorModeIdx = 0;

    if (pInArgs->MonitorModeBufferInputCount == 0 || pInArgs->pMonitorModes == nullptr)
    {
        return STATUS_SUCCESS;
    }
    if (pInArgs->MonitorModeBufferInputCount < modes.size())
    {
        return STATUS_BUFFER_TOO_SMALL;
    }

    for (size_t i = 0; i < modes.size(); ++i)
    {
        pInArgs->pMonitorModes[i] = CreateMonitorMode(
            modes[i].Width,
            modes[i].Height,
            modes[i].Refresh,
            IDDCX_MONITOR_MODE_ORIGIN_MONITORDESCRIPTOR);
    }
    return STATUS_SUCCESS;
}

static NTSTATUS HkmIddCxMonitorGetDefaultDescriptionModes(
    _In_ IDDCX_MONITOR MonitorObject,
    _In_ const IDARG_IN_GETDEFAULTDESCRIPTIONMODES* pInArgs,
    _Out_ IDARG_OUT_GETDEFAULTDESCRIPTIONMODES* pOutArgs)
{
    UNREFERENCED_PARAMETER(MonitorObject);
    HkmVirtualDisplay::DriverConfig cfg{
        HkmVirtualDisplay::DEFAULT_MONITOR_COUNT,
        HkmVirtualDisplay::DEFAULT_WIDTH,
        HkmVirtualDisplay::DEFAULT_HEIGHT,
        HkmVirtualDisplay::DEFAULT_REFRESH
    };
    const auto modes = HkmVirtualDisplay::BuildModeList(cfg);
    pOutArgs->DefaultMonitorModeBufferOutputCount = static_cast<UINT>(modes.size());
    pOutArgs->PreferredMonitorModeIdx = 0;

    if (pInArgs->DefaultMonitorModeBufferInputCount == 0 || pInArgs->pDefaultMonitorModes == nullptr)
    {
        return STATUS_SUCCESS;
    }
    if (pInArgs->DefaultMonitorModeBufferInputCount < modes.size())
    {
        return STATUS_BUFFER_TOO_SMALL;
    }

    for (size_t i = 0; i < modes.size(); ++i)
    {
        pInArgs->pDefaultMonitorModes[i] = CreateMonitorMode(
            modes[i].Width,
            modes[i].Height,
            modes[i].Refresh,
            IDDCX_MONITOR_MODE_ORIGIN_DRIVER);
    }
    return STATUS_SUCCESS;
}

static NTSTATUS HkmIddCxMonitorQueryTargetModes(
    _In_ IDDCX_MONITOR MonitorObject,
    _In_ const IDARG_IN_QUERYTARGETMODES* pInArgs,
    _Out_ IDARG_OUT_QUERYTARGETMODES* pOutArgs)
{
    UNREFERENCED_PARAMETER(MonitorObject);
    HkmVirtualDisplay::DriverConfig cfg{
        HkmVirtualDisplay::DEFAULT_MONITOR_COUNT,
        HkmVirtualDisplay::DEFAULT_WIDTH,
        HkmVirtualDisplay::DEFAULT_HEIGHT,
        HkmVirtualDisplay::DEFAULT_REFRESH
    };
    const auto modes = HkmVirtualDisplay::BuildModeList(cfg);
    pOutArgs->TargetModeBufferOutputCount = static_cast<UINT>(modes.size());

    if (pInArgs->TargetModeBufferInputCount == 0 || pInArgs->pTargetModes == nullptr)
    {
        return STATUS_SUCCESS;
    }
    if (pInArgs->TargetModeBufferInputCount < modes.size())
    {
        return STATUS_BUFFER_TOO_SMALL;
    }

    for (size_t i = 0; i < modes.size(); ++i)
    {
        pInArgs->pTargetModes[i] = CreateTargetMode(modes[i].Width, modes[i].Height, modes[i].Refresh);
    }
    return STATUS_SUCCESS;
}

static NTSTATUS HkmIddCxMonitorAssignSwapChain(
    _In_ IDDCX_MONITOR MonitorObject,
    _In_ const IDARG_IN_SETSWAPCHAIN* pInArgs)
{
    auto* wrapper = GetMonitorContextWrapper(MonitorObject);
    if (wrapper && wrapper->Context)
    {
        wrapper->Context->AssignSwapChain(pInArgs->hSwapChain, pInArgs->RenderAdapterLuid, pInArgs->hNextSurfaceAvailable);
    }
    return STATUS_SUCCESS;
}

static NTSTATUS HkmIddCxMonitorUnassignSwapChain(_In_ IDDCX_MONITOR MonitorObject)
{
    auto* wrapper = GetMonitorContextWrapper(MonitorObject);
    if (wrapper && wrapper->Context)
    {
        wrapper->Context->UnassignSwapChain();
    }
    return STATUS_SUCCESS;
}

static NTSTATUS HkmDeviceAdd(
    _In_ WDFDRIVER Driver,
    _Inout_ PWDFDEVICE_INIT DeviceInit)
{
    UNREFERENCED_PARAMETER(Driver);

    WDF_PNPPOWER_EVENT_CALLBACKS pnpCallbacks;
    WDF_PNPPOWER_EVENT_CALLBACKS_INIT(&pnpCallbacks);
    pnpCallbacks.EvtDeviceD0Entry = HkmDeviceD0Entry;
    WdfDeviceInitSetPnpPowerEventCallbacks(DeviceInit, &pnpCallbacks);

    IDD_CX_CLIENT_CONFIG iddConfig;
    IDD_CX_CLIENT_CONFIG_INIT(&iddConfig);
    iddConfig.EvtIddCxAdapterInitFinished = HkmIddCxAdapterInitFinished;
    iddConfig.EvtIddCxAdapterCommitModes = HkmIddCxAdapterCommitModes;
    iddConfig.EvtIddCxParseMonitorDescription = HkmIddCxParseMonitorDescription;
    iddConfig.EvtIddCxMonitorGetDefaultDescriptionModes = HkmIddCxMonitorGetDefaultDescriptionModes;
    iddConfig.EvtIddCxMonitorQueryTargetModes = HkmIddCxMonitorQueryTargetModes;
    iddConfig.EvtIddCxMonitorAssignSwapChain = HkmIddCxMonitorAssignSwapChain;
    iddConfig.EvtIddCxMonitorUnassignSwapChain = HkmIddCxMonitorUnassignSwapChain;

    NTSTATUS status = IddCxDeviceInitConfig(DeviceInit, &iddConfig);
    if (!NT_SUCCESS(status))
    {
        return status;
    }

    WDF_OBJECT_ATTRIBUTES attrs;
    WDF_OBJECT_ATTRIBUTES_INIT_CONTEXT_TYPE(&attrs, DeviceContextWrapper);
    attrs.EvtCleanupCallback = HkmDeviceContextCleanup;

    WDFDEVICE device = nullptr;
    status = WdfDeviceCreate(&DeviceInit, &attrs, &device);
    if (!NT_SUCCESS(status))
    {
        return status;
    }

    status = IddCxDeviceInitialize(device);
    if (!NT_SUCCESS(status))
    {
        return status;
    }

    auto* wrapper = GetDeviceContextWrapper(device);
    wrapper->Context = new HkmVirtualDisplay::DeviceContext(device);
    return STATUS_SUCCESS;
}

extern "C" NTSTATUS DriverEntry(
    _In_ PDRIVER_OBJECT DriverObject,
    _In_ PUNICODE_STRING RegistryPath)
{
    WDF_DRIVER_CONFIG config;
    WDF_DRIVER_CONFIG_INIT(&config, HkmDeviceAdd);
    return WdfDriverCreate(DriverObject, RegistryPath, WDF_NO_OBJECT_ATTRIBUTES, &config, WDF_NO_HANDLE);
}
