--!strict
-- Tik-Tok App Shortcut for GTA VI Smartphone (VODKA + VISE v0.5.0)
-- Registers the "Tik-Tok" shortcut with its custom icon on the native phone
-- home grid and signals vodka_tiktok.dll to render live WebView2 frames
-- directly inside the game's 3D phone screen render target (zero drift).

local ICON_PATH = "tiktok/icon.png"
local APP_ID_NAME = "tiktok"
local APP_LABEL = "Tik-Tok"
local RETRY_SECONDS = 2.0

local DEFAULT_RECT = {
    x = 0.775,
    y = 0.445,
    w = 0.175,
    h = 0.485,
}

local app_id: number? = nil
local icon_key: string? = nil
local retry_timer = 0.0
local was_phone_open = false
local tiktok_active = false
local said_offline = false

local function is_finite(n: unknown): boolean
    return type(n) == "number" and n == n and n ~= math.huge and n ~= -math.huge
end

local function emit_ipc(msg: string)
    pcall(vise.log, "__TIKTOK_IPC__ " .. msg)
end

local function get_phone_rect(): (number, number, number, number)
    if type(vise.gameui) == "table" and type(vise.gameui.phone) == "table" and type(vise.gameui.phone.screen_rect) == "function" then
        local ok, rx, ry, rw, rh = pcall(vise.gameui.phone.screen_rect)
        if ok and is_finite(rx) and is_finite(ry) and is_finite(rw) and is_finite(rh) then
            local nw = rw :: number
            local nh = rh :: number
            if nw > 0.01 and nh > 0.01 then
                return rx :: number, ry :: number, nw, nh
            end
        end
    end
    return DEFAULT_RECT.x, DEFAULT_RECT.y, DEFAULT_RECT.w, DEFAULT_RECT.h
end

vise.on_tick(function(dt: number)
    if type(vise.gameui) ~= "table" or not vise.gameui.available() then
        if not said_offline then
            said_offline = true
            local status = if type(vise.gameui) == "table" then tostring(vise.gameui.status()) else "vise.gameui unavailable"
            vise.log("tiktok: gameui waiting (" .. status .. ")")
        end
        return
    end
    said_offline = false

    local phone = vise.gameui.phone
    if type(phone) ~= "table" then
        return
    end

    if app_id == nil then
        retry_timer -= dt
        if retry_timer <= 0.0 then
            retry_timer = RETRY_SECONDS

            if icon_key == nil and type(vise.gameui.picture_load) == "function" then
                local ok_pic, key, reason = pcall(vise.gameui.picture_load, ICON_PATH, APP_LABEL)
                if ok_pic and type(key) == "string" and key ~= "" then
                    icon_key = key
                    vise.log("tiktok: icon loaded key=" .. key)
                elseif ok_pic and type(key) == "number" and key ~= 0 then
                    icon_key = tostring(key)
                    vise.log("tiktok: icon loaded key=" .. tostring(key))
                else
                    vise.log("tiktok: icon load pending (" .. tostring(reason or key) .. ")")
                end
            end

            if icon_key ~= nil and type(phone.app_add) == "function" then
                local ok_add, id, err = pcall(phone.app_add, APP_ID_NAME, APP_LABEL, icon_key)
                if ok_add and type(id) == "number" then
                    app_id = id
                    vise.log("tiktok: phone app registered id=" .. tostring(id))
                else
                    vise.log("tiktok: app_add pending (" .. tostring(err or id) .. ")")
                end
            end
        end
    else
        if type(phone.app_poll) == "function" then
            local ok_poll, opened, err = pcall(phone.app_poll, app_id)
            if ok_poll then
                if opened == app_id then
                    tiktok_active = true
                    local x, y, w, h = get_phone_rect()
                    emit_ipc(string.format("OPEN x=%.4f y=%.4f w=%.4f h=%.4f", x, y, w, h))
                elseif err == "not_found" then
                    vise.log("tiktok: app_poll returned not_found, re-registering")
                    app_id = nil
                    retry_timer = 0.0
                end
            end
        end
    end

    local phone_open = false
    if type(phone.is_open) == "function" then
        local ok_open, res = pcall(phone.is_open)
        if ok_open and res == true then
            phone_open = true
        end
    end

    if not was_phone_open and phone_open then
        emit_ipc("PHONE_OPEN")
    elseif was_phone_open and not phone_open then
        emit_ipc("PHONE_CLOSED")
        if tiktok_active then
            tiktok_active = false
        end
    end
    was_phone_open = phone_open
end)

vise.on_unload(function(reason: string)
    emit_ipc("CLOSE")
    tiktok_active = false
    if reason ~= "shutdown" and app_id ~= nil and type(vise.gameui) == "table" and type(vise.gameui.phone) == "table" and type(vise.gameui.phone.app_remove) == "function" then
        pcall(vise.gameui.phone.app_remove, app_id)
    end
    app_id = nil
end)
